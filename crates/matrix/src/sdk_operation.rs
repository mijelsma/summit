use std::{future::Future, pin::Pin};

#[cfg(not(target_family = "wasm"))]
pub(crate) fn run_sdk_operation<T: Send + 'static, E: Send + 'static>(
    operation: impl Future<Output = Result<T, E>> + Send + 'static,
    interrupted: E,
) -> Pin<Box<dyn Future<Output = Result<T, E>>>> {
    Box::pin(async move {
        // Matrix SDK callbacks can access the OS credential store. Keep them
        // off the UI thread and abort the operation when its caller goes away.
        let mut tasks = tokio::task::JoinSet::new();
        tasks.spawn(operation);
        tasks
            .join_next()
            .await
            .expect("one SDK task")
            .map_err(|_| interrupted)?
    })
}

#[cfg(target_family = "wasm")]
pub(crate) fn run_sdk_operation<T: 'static, E: 'static>(
    operation: impl Future<Output = Result<T, E>> + 'static,
    interrupted: E,
) -> Pin<Box<dyn Future<Output = Result<T, E>>>> {
    Box::pin(async move {
        use std::{future::poll_fn, pin::pin, task::Poll};

        use futures_channel::oneshot;

        let (mut sender, receiver) = oneshot::channel();
        // IndexedDB requests must resume within the current event-loop task.
        // Drive the SDK future on the microtask queue and return only its result
        // to the caller's executor.
        wasm_bindgen_futures::spawn_local(async move {
            let mut operation = pin!(operation);
            let result = poll_fn(|cx| {
                if sender.poll_canceled(cx).is_ready() {
                    return Poll::Ready(None);
                }
                operation.as_mut().poll(cx).map(Some)
            })
            .await;
            if let Some(result) = result {
                let _ = sender.send(result);
            }
        });
        receiver.await.map_err(|_| interrupted)?
    })
}

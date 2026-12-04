use std::io;

use tokio::runtime::Builder;

pub(crate) fn run_with_io(run: impl FnOnce()) -> io::Result<()> {
    let runtime = Builder::new_multi_thread()
        .thread_name("matrix-workspace-io")
        .enable_all()
        .build()?;
    // GPUI polls its foreground futures on the UI thread. Entering the runtime
    // makes Tokio's network and timer drivers available to the native Matrix SDK
    // while GPUI continues to own the event loop.
    let _runtime_context = runtime.enter();
    run();
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, net::SocketAddr, rc::Rc};

    use gpui_kit::TestAppContext;

    use super::*;

    #[gpui_kit::test]
    fn gpui_foreground_tasks_can_use_tokio_io(cx: &mut TestAppContext) {
        assert!(tokio::runtime::Handle::try_current().is_err());
        let listening = Rc::new(Cell::new(false));
        run_with_io(|| {
            cx.update(|cx| {
                let listening = listening.clone();
                cx.spawn(async move |_| {
                    let address = SocketAddr::from(([127, 0, 0, 1], 0));
                    let socket = tokio::net::TcpListener::bind(address)
                        .await
                        .expect("GPUI task should be able to open a Tokio socket");
                    assert_ne!(socket.local_addr().unwrap().port(), 0);
                    listening.set(true);
                })
                .detach();
            });
            cx.run_until_parked();
        })
        .expect("native I/O runtime should start");
        assert!(listening.get());
        assert!(tokio::runtime::Handle::try_current().is_err());
    }
}

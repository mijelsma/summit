use gpui_kit::{
    Context, Task, Window,
    component::{
        IndexPath,
        list::{ListDelegate, ListState},
    },
};

// Apply the fresh list selection after GPUI seeds it from the previous layout.
pub(crate) fn select_first_search_result<D: ListDelegate>(
    has_matches: impl Fn(&D) -> bool + 'static,
    window: &mut Window,
    cx: &mut Context<ListState<D>>,
) -> Task<()> {
    let list = cx.weak_entity();
    window.defer(cx, move |window, cx| {
        let _ = list.update(cx, |list, cx| {
            let first = has_matches(list.delegate()).then_some(IndexPath::default());
            list.set_selected_index(first, window, cx);
            cx.notify();
        });
    });
    cx.notify();
    Task::ready(())
}

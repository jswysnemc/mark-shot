//! 【输入测试】【多座席】按协议对象记录指针的创建和释放

use super::{Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, State};
use wayland_server::protocol::{wl_pointer, wl_seat};

impl GlobalDispatch<wl_seat::WlSeat, usize> for State {
    /// 【输入测试】【座席绑定】按 index 声明仅有指针能力的座席，无返回值
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        seat: New<wl_seat::WlSeat>,
        index: &usize,
        data: &mut DataInit<'_, Self>,
    ) {
        let seat = data.init(seat, *index);
        seat.name(format!("seat{index}"));
        seat.capabilities(wl_seat::Capability::Pointer);
    }
}

impl Dispatch<wl_seat::WlSeat, usize> for State {
    /// 【输入测试】【指针创建】按 request 初始化指针并记录所属座席 index，无返回值
    fn request(
        state: &mut Self,
        _: &Client,
        _: &wl_seat::WlSeat,
        request: wl_seat::Request,
        index: &usize,
        _: &DisplayHandle,
        data: &mut DataInit<'_, Self>,
    ) {
        if let wl_seat::Request::GetPointer { id } = request {
            data.init(id, *index);
            state.snapshot.bound_pointers.push(*index);
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, usize> for State {
    /// 【输入测试】【指针释放】按 request 记录释放的座席 index，无返回值
    fn request(
        state: &mut Self,
        _: &Client,
        _: &wl_pointer::WlPointer,
        request: wl_pointer::Request,
        index: &usize,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        if let wl_pointer::Request::Release = request {
            state.snapshot.released_pointers.push(*index);
        }
    }
}

//! Request the full RandR monitor once per geometry. The work area belongs
//! to the icon projection, not the native window. A WM may assign a different
//! client rectangle; that is never a reason to configure the window again.
use x11rb::protocol::xproto::{ConfigureWindowAux, ConnectionExt as _, Window};
use x11rb::rust_connection::RustConnection;

use super::list_monitors;

#[derive(Default)]
pub(super) struct Placement {
    requested: Option<[i32; 4]>,
}

impl Placement {
    fn request(&mut self, rect: [i32; 4]) -> Result<Option<ConfigureWindowAux>, String> {
        if self.requested == Some(rect) {
            return Ok(None);
        }
        let [left, top, right, bottom] = rect;
        let width = i64::from(right) - i64::from(left);
        let height = i64::from(bottom) - i64::from(top);
        // X11 ConfigureWindow encodes INT16 coordinates and CARD16 sizes in
        // four 32-bit slots. Reject invalid values instead of wrapping them.
        if i16::try_from(left).is_err()
            || i16::try_from(top).is_err()
            || !(1..=i64::from(u16::MAX)).contains(&width)
            || !(1..=i64::from(u16::MAX)).contains(&height)
        {
            return Err(format!("ungültiges RandR-Rechteck {rect:?}"));
        }
        self.requested = Some(rect);
        Ok(Some(ConfigureWindowAux::new()
            .x(left)
            .y(top)
            .width(width as u32)
            .height(height as u32)))
    }

    pub(super) fn update(
        &mut self,
        conn: &RustConnection,
        root: Window,
        screen: usize,
        window: Window,
        monitor: &str,
    ) -> Result<(), String> {
        let target = list_monitors(conn, root, screen)
            .into_iter()
            .find(|output| output.key == monitor)
            .and_then(|output| output.rect);
        let Some(target) = target else {
            // No fallback to a different output during monitor removal.
            return Ok(());
        };
        if let Some(request) = self.request(target)? {
            conn.configure_window(window, &request)
                .map_err(|error| error.to_string())?
                .check()
                .map_err(|error| error.to_string())?;
        }
        Ok(())
    }
}

#[test]
fn g_desk_5_randr_requests_once_per_physical_geometry() -> Result<(), String> {
    let mut placement = Placement::default();
    for x in [1920, -1920] {
        let rect = [x, 0, x + 1920, 1080];
        let request = placement.request(rect)?.ok_or("fehlende Platzierung")?;
        assert_eq!(request.x, Some(x));
        assert_eq!(request.width, Some(1920));
        assert_eq!(request.height, Some(1080));
        assert!(placement.request(rect)?.is_none());
    }
    assert!(placement.request([0, 0, 0, 1080]).is_err());
    assert!(placement.request([i32::MIN, 0, i32::MAX, 1080]).is_err());
    Ok(())
}

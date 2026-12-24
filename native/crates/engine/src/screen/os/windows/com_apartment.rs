//! One successful CoInitializeEx owns exactly one matching release on the
//! calling thread. An existing STA remains owned by its original caller.
use std::cell::OnceCell;
use std::io;
use std::marker::PhantomData;
use std::rc::Rc;
use windows::core::HRESULT;
use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

pub(super) struct Apartment {
    owned: bool,
    _thread: PhantomData<Rc<()>>,
}

fn owns_initialization(status: HRESULT) -> io::Result<bool> {
    if status == RPC_E_CHANGED_MODE {
        return Ok(false);
    }
    status.ok().map_err(io::Error::other)?;
    Ok(true) // Both S_OK and S_FALSE increment the COM count.
}

impl Apartment {
    pub(super) fn enter() -> io::Result<Self> {
        // SAFETY: null reserved pointer; no interface has been created yet.
        let status = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        Ok(Self {
            owned: owns_initialization(status)?,
            _thread: PhantomData,
        })
    }
}

impl Drop for Apartment {
    fn drop(&mut self) {
        if self.owned {
            // SAFETY: a successful initialization on this same thread.
            unsafe { CoUninitialize() };
        }
    }
}

/// MF resources can outlive a call. Keep the MTA joined until this thread
/// exits. A borrowed STA or an error is never cached as our own reference.
pub(super) fn ensure_com() -> io::Result<()> {
    thread_local! {
        static READY: OnceCell<Apartment> = const { OnceCell::new() };
    }
    READY.try_with(|ready| {
        if ready.get().is_none() {
            let apartment = Apartment::enter()?;
            if apartment.owned {
                let _ = ready.set(apartment);
            }
        }
        Ok(())
    }).map_err(|_| io::Error::other("COM thread is exiting"))?
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Foundation::{E_FAIL, S_FALSE, S_OK};

    #[test]
    fn screen_task_com_releases_only_successful_initializations() {
        assert!(owns_initialization(S_OK).unwrap());
        assert!(owns_initialization(S_FALSE).unwrap());
        assert!(!owns_initialization(RPC_E_CHANGED_MODE).unwrap());
        assert!(owns_initialization(E_FAIL).is_err());
    }
}

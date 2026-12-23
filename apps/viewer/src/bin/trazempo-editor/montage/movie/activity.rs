use objc2::{
    rc::{Retained, autoreleasepool},
    runtime::ProtocolObject,
};
use objc2_foundation::{NSActivityOptions, NSObjectProtocol, NSProcessInfo, ns_string};

pub(super) struct ExportActivity(Option<Retained<ProtocolObject<dyn NSObjectProtocol>>>);

impl ExportActivity {
    pub(super) fn begin() -> Self {
        let token = autoreleasepool(|_| {
            // Keep only this export active; allow idle system sleep and don't
            // change the process's termination policy.
            let options = NSActivityOptions::UserInitiatedAllowingIdleSystemSleep
                - (NSActivityOptions::SuddenTerminationDisabled
                    | NSActivityOptions::AutomaticTerminationDisabled);
            NSProcessInfo::processInfo()
                .beginActivityWithOptions_reason(options, ns_string!("Export montage MP4"))
        });
        #[cfg(test)]
        eprintln!("montage activity begin");
        Self(Some(token))
    }
}

impl Drop for ExportActivity {
    fn drop(&mut self) {
        autoreleasepool(|_| {
            let token = self.0.take().expect("live export activity");
            // SAFETY: this is the token returned by beginActivity above, and
            // this private guard ends it once, on the worker that began it.
            unsafe { NSProcessInfo::processInfo().endActivity(&token) };
        });
        #[cfg(test)]
        eprintln!("montage activity end");
    }
}

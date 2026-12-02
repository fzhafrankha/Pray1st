//! Desktop `App` in Jakarta for tests.
use std::path::Path;

use pray1st_core::testutil::{FakeHttp, wib};
use pray1st_ui::testsupport::{MQ_URL, MYQURAN};

use crate::app::App;
use crate::config::DesktopConfig;

pub fn desktop_app_jakarta(dir: &Path) -> App {
    let a = App::new(
        dir,
        DesktopConfig::embedded(),
        Box::new(FakeHttp::with(MQ_URL, MYQURAN)),
        wib(1, 0, 0),
    )
    .unwrap();
    // Plan task 8 replaces this with `App::set_location(.., LocSource::Os, ..)`.
    a.engine()
        .set_location(-6.2088, 106.8456, wib(1, 0, 0))
        .unwrap();
    a
}

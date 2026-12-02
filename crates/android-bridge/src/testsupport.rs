//! Jakarta `App` for this crate's tests; the Engine fixtures live in `pray1st_ui::testsupport`.
use std::path::Path;

use pray1st_core::testutil::{FakeHttp, wib};

pub use pray1st_ui::testsupport::*;

use crate::app::App;

pub fn jakarta_app(dir: &Path) -> App {
    let a = App::new(
        dir,
        "phone",
        Box::new(FakeHttp::with(MQ_URL, MYQURAN)),
        wib(1, 0, 0),
    )
    .unwrap();
    a.engine()
        .set_location(-6.2088, 106.8456, wib(1, 0, 0))
        .unwrap();
    a
}

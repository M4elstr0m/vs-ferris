# use vsferris::prelude::*;
# fn demo(api: ServerApi) {
// Once, five seconds from now. The argument is the seconds that went by.
api.event().register_callback(|seconds| println!("{seconds} s later"), 5000);
# }

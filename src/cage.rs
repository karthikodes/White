//! The page in the closed frame of a part. It is the same for everybody and says nothing about anybody. Its policy leaves a
//! part nothing to load and nowhere to go: `sandbox allow-scripts` gives it an origin that is nobody's, only the one script of
//! White may run in its document (`web/src/part/shell.ts`), and that lets the part's own script run in a worker. It has to:
//! in a document a script can send data out over WebRTC, which no policy of today's browsers stops, take the keyboard, and
//! hold up the whole board. `web/tests/cage.test.ts` has the attacks.

use axum::http::{HeaderName, header};
use axum::response::{IntoResponse, Response};

/// Everything a browser can be asked for that needs a right.
const RIGHTS: &str = "camera=(), microphone=(), geolocation=(), clipboard-read=(), clipboard-write=(), display-capture=(), fullscreen=(), payment=(), usb=(), serial=(), hid=(), midi=(), bluetooth=(), local-fonts=(), screen-wake-lock=(), storage-access=(), web-share=()";

pub async fn page(script: Vec<u8>) -> Response {
    // Another word each time, so nothing that a part brings along can be marked with it.
    let word = crate::door::secret();
    let policy = format!(
        "default-src 'none'; script-src 'nonce-{word}'; worker-src blob:; style-src 'unsafe-inline'; img-src data:; font-src data:; connect-src 'none'; \
         frame-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'self'; sandbox allow-scripts"
    );
    let html = format!(
        "<!doctype html><meta charset=utf-8><title>Part</title><style>html,body{{margin:0;height:100%;overflow:hidden;background:none}}#part{{height:100%;font:15px/1.4 system-ui,sans-serif}}*{{box-sizing:border-box}}</style>\
         <body><div id=part></div><script nonce=\"{word}\">{}</script>",
        String::from_utf8_lossy(&script)
    );
    let head = [
        (header::CONTENT_TYPE, "text/html; charset=utf-8".to_string()),
        (header::CACHE_CONTROL, "no-store".into()),
        (header::CONTENT_SECURITY_POLICY, policy),
        (HeaderName::from_static("permissions-policy"), RIGHTS.into()),
        // Looking up a name is a message, too.
        (HeaderName::from_static("x-dns-prefetch-control"), "off".into()),
    ];
    (head, html).into_response()
}

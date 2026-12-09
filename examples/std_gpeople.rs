//! # Std catalogue
//!
//! Std catalogue: list the authenticated user's connections.
//!
//! Lists the contacts (connections) with their names, and prints each
//! one. Needs an OAuth 2.0 access token with the contacts scope, read
//! from the `GPEOPLE_ACCESS_TOKEN` environment variable:
//!
//! ```sh
//! GPEOPLE_ACCESS_TOKEN="<token>" cargo run --example std_gpeople
//! ```
//!
//! The crate picks no TLS provider: this example's catalogue takes
//! io-free-hosts' std net module with the provider its dev-dependency
//! enables (`rustls-ring`).

use std::{env, sync::Arc};

use io_free_hosts::net::view::NetView;
use io_gpeople::v1::{
    client::{GpeopleRun, GpeopleSession},
    rest::people::GpeoplePersonField,
};
use secrecy::SecretString;

io_free::app! {
    net: io_free_hosts::net::std;
    env: io_free_hosts::env::std;
}

/// The application's configuration: the net view alone, shared with the
/// net module.
struct Config(Arc<NetView>);

impl AsRef<Arc<NetView>> for Config {
    fn as_ref(&self) -> &Arc<NetView> {
        &self.0
    }
}

fn main() {
    env_logger::try_init().ok();

    let token = env::var("GPEOPLE_ACCESS_TOKEN").expect("GPEOPLE_ACCESS_TOKEN not set");
    let http_auth = SecretString::from(format!("Bearer {token}"));

    let config = Config(Arc::new(NetView::default()));
    let mut app = App::new(&config);
    let mut session = GpeopleSession::new(http_auth);

    let fields = [GpeoplePersonField::Names];
    let page = app
        .gpeople_connection_list(&mut session, &fields, &Default::default())
        .unwrap();

    for connection in &page.connections {
        for name in &connection.names {
            println!("{}: {:?}", connection.resource_name, name.display_name);
        }
    }
}

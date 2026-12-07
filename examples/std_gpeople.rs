//! # Std client
//!
//! Std client: list the authenticated user's connections.
//!
//! Lists the contacts (connections) with their names, and prints each
//! one. Needs an OAuth 2.0 access token with the contacts scope, read
//! from the `GPEOPLE_ACCESS_TOKEN` environment variable:
//!
//! ```sh
//! GPEOPLE_ACCESS_TOKEN="<token>" cargo run --example std_gpeople
//! ```
//!
//! The crate picks no TLS provider: this example takes the one its
//! dev-dependency on pimalaya-stream enables (`rustls-ring`).

use std::env;

use io_gpeople::v1::{
    client::{GpeopleClient, std::GpeopleClientStd},
    rest::people::GpeoplePersonField,
};
use secrecy::SecretString;

fn main() {
    env_logger::try_init().ok();

    let token = env::var("GPEOPLE_ACCESS_TOKEN").expect("GPEOPLE_ACCESS_TOKEN not set");
    let http_auth = SecretString::from(format!("Bearer {token}"));

    let mut client = GpeopleClientStd::new(http_auth, Default::default());

    let page = client
        .connection_list(&[GpeoplePersonField::Names], &Default::default())
        .unwrap();

    for connection in &page.connections {
        for name in &connection.names {
            println!("{}: {:?}", connection.resource_name, name.display_name);
        }
    }
}

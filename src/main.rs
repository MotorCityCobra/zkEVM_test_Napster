use eyre::Result;

// NOTE: replace `royalty_demo` with your Cargo package name if different.
// For a package named `royalty-demo`, the crate name is `royalty_demo`.
use royalty_demo::logic;

#[tokio::main]
async fn main() -> Result<()> {
    logic::run().await
}

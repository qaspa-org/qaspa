use crate::imports::*;

#[derive(Default, Handler)]
#[help("Disconnect from the kaspa network")]
pub struct Disconnect;

impl Disconnect {
    async fn main(self: Arc<Self>, ctx: &Arc<dyn Context>, _argv: Vec<String>, _cmd: &str) -> Result<()> {
        let ctx = ctx.clone().downcast_arc::<KaspaCli>()?;
        if ctx.wallet().try_wrpc_client().is_some() {
            ctx.wallet().disconnect_node().await?;
        } else {
            terrorln!(ctx, "Unable to disconnect from non-wRPC client");
        }
        Ok(())
    }
}

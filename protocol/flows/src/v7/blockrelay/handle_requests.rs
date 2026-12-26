use crate::{block_requests::parse_block_request, flow_context::FlowContext, flow_trait::Flow};
use kaspa_core::debug;
use kaspa_p2p_lib::{
    IncomingRoute, Router,
    common::ProtocolError,
    convert::header::HeaderFormat,
    dequeue_with_request_id, make_message, make_response,
    pb::{InvRelayBlockMessage, kaspad_message::Payload},
};
use std::sync::Arc;

pub struct HandleRelayBlockRequests {
    ctx: FlowContext,
    router: Arc<Router>,
    incoming_route: IncomingRoute,
    header_format: HeaderFormat,
}

#[async_trait::async_trait]
impl Flow for HandleRelayBlockRequests {
    fn router(&self) -> Option<Arc<Router>> {
        Some(self.router.clone())
    }

    async fn start(&mut self) -> Result<(), ProtocolError> {
        self.start_impl().await
    }
}

impl HandleRelayBlockRequests {
    pub fn new(ctx: FlowContext, router: Arc<Router>, incoming_route: IncomingRoute, header_format: HeaderFormat) -> Self {
        Self { ctx, router, incoming_route, header_format }
    }

    async fn start_impl(&mut self) -> Result<(), ProtocolError> {
        // We begin by sending the current sink to the new peer. This is to help nodes to exchange
        // state even if no new blocks arrive for some reason.
        // Note: in go-kaspad this was done via a dedicated one-time flow.
        self.send_sink().await?;

        loop {
            let (msg, request_id) = dequeue_with_request_id!(self.incoming_route, Payload::RequestRelayBlocks)?;
            let hashes = parse_block_request(msg.hashes)?;

            let session = self.ctx.consensus().unguarded_session();

            for hash in hashes {
                self.router
                    .enqueue_block_response(|| async {
                        let block = session.async_get_block(hash).await?;
                        Ok(make_response!(Payload::Block, (self.header_format, &block).into(), request_id))
                    })
                    .await?;
                debug!("relayed block with hash {} to peer {}", hash, self.router);
            }
        }
    }

    async fn send_sink(&mut self) -> Result<(), ProtocolError> {
        let session = self.ctx.consensus().unguarded_session();
        let is_in_transitional_ibd_state = session.async_is_consensus_in_transitional_ibd_state().await;
        drop(session);
        // The sink may miss block body while in a transitional state, hence syncing with others must be prevented in the meanwhile
        if is_in_transitional_ibd_state {
            return Ok(());
        }
        let sink = self.ctx.consensus().unguarded_session().async_get_sink().await;
        if sink == self.ctx.config.genesis.hash {
            return Ok(());
        }
        self.router.enqueue(make_message!(Payload::InvRelayBlock, InvRelayBlockMessage { hash: Some(sink.into()) })).await?;
        Ok(())
    }
}

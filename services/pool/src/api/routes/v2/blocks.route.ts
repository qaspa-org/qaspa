/**
 * Blocks API Route (v2)
 *
 * Thin controller using BlocksApiService.
 */

import { Router, type Request, type Response } from 'express';
import type { BlocksApiService, BlockStatus } from '../../services';
import { getErrorMessage } from '../../../utils/errors';
import logger from '../../../utils/logger';

export function createBlocksRouteV2(blocksService: BlocksApiService): Router {
  const router = Router();

  // List blocks
  router.get('/blocks', (req: Request, res: Response) => {
    void (async (): Promise<void> => {
      try {
        const page = Math.max(1, parseInt(req.query.page as string, 10) || 1);
        const limit = Math.min(
          100,
          Math.max(1, parseInt(req.query.limit as string, 10) || 50)
        );
        const status = req.query.status as BlockStatus | undefined;
        const minerId = req.query.minerId as string | undefined;

        // Validate status
        const validStatuses: BlockStatus[] = [
          'PENDING',
          'CONFIRMED',
          'ORPHANED',
          'REJECTED',
        ];
        const validStatus =
          status && validStatuses.includes(status) ? status : undefined;

        const result = await blocksService.listBlocks({
          page,
          limit,
          status: validStatus,
          minerId,
        });

        res.json(result);
      } catch (error) {
        const message = getErrorMessage(error);
        logger.error(`Blocks API error: ${message}`);
        res.status(500).json({ error: 'Internal server error' });
      }
    })();
  });

  // Get block by hash
  router.get('/blocks/:hash', (req: Request<{ hash: string }>, res: Response) => {
    void (async (): Promise<void> => {
      try {
        const { hash } = req.params;
        const block = await blocksService.getBlockByHash(hash);

        if (!block) {
          res.status(404).json({ error: 'Block not found' });
          return;
        }

        res.json(block);
      } catch (error) {
        const message = getErrorMessage(error);
        logger.error(`Block detail API error: ${message}`);
        res.status(500).json({ error: 'Internal server error' });
      }
    })();
  });

  return router;
}

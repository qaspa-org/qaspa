/**
 * Miners API Route (v2)
 *
 * Thin controller using MinersApiService.
 */

import { Router, type Request, type Response } from 'express';
import type { MinersApiService } from '../../services';
import { getErrorMessage } from '../../../utils/errors';
import logger from '../../../utils/logger';

type FilterType = 'online' | 'offline' | 'stealth' | 'regular';
type SortBy =
  | 'balance'
  | 'totalPaid'
  | 'totalEarned'
  | 'lastShareAt'
  | 'firstSeenAt';

export function createMinersRouteV2(minersService: MinersApiService): Router {
  const router = Router();

  // List miners
  router.get('/miners', (req: Request, res: Response) => {
    void (async (): Promise<void> => {
      try {
        const page = Math.max(1, parseInt(req.query.page as string, 10) || 1);
        const limit = Math.min(
          100,
          Math.max(1, parseInt(req.query.limit as string, 10) || 50)
        );
        const filter = req.query.filter as FilterType | undefined;
        const sortByRaw = req.query.sortBy as string | undefined;
        const sortOrder =
          (req.query.sortOrder as string) === 'asc' ? 'asc' : 'desc';

        // Validate filter
        const validFilters: FilterType[] = [
          'online',
          'offline',
          'stealth',
          'regular',
        ];
        const validFilter =
          filter && validFilters.includes(filter) ? filter : undefined;

        // Validate sortBy
        const validSortColumns: SortBy[] = [
          'balance',
          'totalPaid',
          'totalEarned',
          'lastShareAt',
          'firstSeenAt',
        ];
        const validSortBy: SortBy =
          sortByRaw && validSortColumns.includes(sortByRaw as SortBy)
            ? (sortByRaw as SortBy)
            : 'balance';

        const result = await minersService.listMiners({
          page,
          limit,
          filter: validFilter,
          sortBy: validSortBy,
          sortOrder,
        });

        res.json(result);
      } catch (error) {
        const message = getErrorMessage(error);
        logger.error(`Miners API error: ${message}`);
        res.status(500).json({ error: 'Internal server error' });
      }
    })();
  });

  // Get miner by ID
  router.get('/miners/:id', (req: Request<{ id: string }>, res: Response) => {
    void (async (): Promise<void> => {
      try {
        const { id } = req.params;
        const miner = await minersService.getMinerById(id);

        if (!miner) {
          res.status(404).json({ error: 'Miner not found' });
          return;
        }

        res.json(miner);
      } catch (error) {
        const message = getErrorMessage(error);
        logger.error(`Miner detail API error: ${message}`);
        res.status(500).json({ error: 'Internal server error' });
      }
    })();
  });

  return router;
}

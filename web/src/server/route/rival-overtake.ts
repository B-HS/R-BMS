import { NextResponse } from 'next/server'
import { compose } from '@server/compose'
import type { RivalOvertakeListOutput } from '@server/dto/rival-overtake'
import { createAppError } from '@server/lib/error'
import { ERROR_CODE } from '@server/lib/error-code'
import { withBearerOrSession } from '@server/lib/with-api-token'
import { withErrorHandling } from '@server/lib/with-error-handling'
import { RATE_LIMIT, enforceUserRateLimit } from '@server/lib/with-rate-limit'
import type { AuthService } from '@server/service/domain/auth/auth.service'
import type { RivalOvertakeService } from '@server/service/domain/rival-overtake/rival-overtake.service'

export type RivalOvertakeRouteDeps = {
    authService: Pick<AuthService, 'resolveSessionUser' | 'resolveApiTokenUser'>
    rivalOvertakeService: RivalOvertakeService
}

type PlayerContext = { params: Promise<{ playerId: string }> }

const PRIVATE_HEADERS = { 'Cache-Control': 'private, no-store' }
const RATE_LIMIT_SCOPE = 'rival-overtakes'

/** The charts a rival took from the signed-in player lately. Only the player themselves may ask. */
export const createRivalOvertakeRoute = (resolveDeps: () => RivalOvertakeRouteDeps = compose) =>
    withErrorHandling(async (request: Request, context: PlayerContext) => {
        const deps = resolveDeps()
        return withBearerOrSession(deps.authService)(async (_request, playerContext: PlayerContext, user) => {
            const { playerId } = await playerContext.params
            if (user.loginId !== playerId) throw createAppError(ERROR_CODE.FORBIDDEN, { playerId })
            enforceUserRateLimit(RATE_LIMIT_SCOPE, user.id, RATE_LIMIT.DASHBOARD)
            const overtakes = await deps.rivalOvertakeService.listByUserId({ userId: user.id, now: Date.now() })
            return NextResponse.json({ overtakes } satisfies RivalOvertakeListOutput, { headers: PRIVATE_HEADERS })
        })(request, context)
    })

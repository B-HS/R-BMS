import { randomUUID } from 'node:crypto'
import { NextResponse } from 'next/server'
import { compose } from '@server/compose'
import { getEnv, type Env } from '@server/lib/env'
import { createAppError } from '@server/lib/error'
import { ERROR_CODE } from '@server/lib/error-code'
import { withApiToken } from '@server/lib/with-api-token'
import { withErrorHandling } from '@server/lib/with-error-handling'
import { RATE_LIMIT, enforceUserRateLimit } from '@server/lib/with-rate-limit'
import type { AuthService } from '@server/service/domain/auth/auth.service'
import { readMatchTicketConfig, signMatchTicket } from '@server/service/domain/match/match-ticket'

export type MatchRouteDeps = { authService: Pick<AuthService, 'resolveApiTokenUser'> }

const PRIVATE_HEADERS = { 'Cache-Control': 'private, no-store' }

/** Hands a signed-in client a ticket into the match server and the server's address. */
export const createMatchTicketRoute = (resolveDeps: () => MatchRouteDeps = compose, resolveEnv: () => Env = getEnv) =>
    withErrorHandling(async (request: Request, context: unknown) => {
        const config = readMatchTicketConfig(resolveEnv())
        if (!config.ok) throw createAppError(ERROR_CODE.SERVICE_NOT_CONFIGURED, { reason: config.reason })
        const { authService } = resolveDeps()
        return withApiToken({ resolveApiTokenUser: authService.resolveApiTokenUser })((_request, _context, user) => {
            enforceUserRateLimit('match-ticket', user.id, RATE_LIMIT.MATCH_TICKET)
            const player = { id: user.id, name: user.name || user.loginId }
            const ticket = signMatchTicket({ key: config.key, player, now: Date.now(), jti: randomUUID() })
            return NextResponse.json({ ticket, url: config.url }, { headers: PRIVATE_HEADERS })
        })(request, context)
    })

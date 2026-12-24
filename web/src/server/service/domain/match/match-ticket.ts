import { createPrivateKey, sign, type KeyObject } from 'node:crypto'
import type { Env } from '@server/lib/env'

export const MATCH_TICKET_VERSION = 1
export const MATCH_TICKET_LIFETIME_S = 60

const MS_PER_SECOND = 1000
const SECURE_PROTOCOL = 'wss:'
const LOCAL_PROTOCOL = 'ws:'
const LOCAL_HOSTS = ['localhost', '127.0.0.1']

const parseUrl = (text: string) => (URL.canParse(text) ? new URL(text) : null)

const isServerUrl = (text: string) => {
    const url = parseUrl(text)
    if (!url) return false
    return url.protocol === SECURE_PROTOCOL || (url.protocol === LOCAL_PROTOCOL && LOCAL_HOSTS.includes(url.hostname))
}

const readSigningKey = (base64: string) => {
    try {
        const key = createPrivateKey({ key: Buffer.from(base64, 'base64'), format: 'der', type: 'pkcs8' })
        return key.asymmetricKeyType === 'ed25519' ? key : null
    } catch {
        return null
    }
}

/**
 * Reads where the match server is (`MATCH_SERVER_URL`) and the key its tickets are signed with (`MATCH_TICKET_PRIVATE_KEY`, base64
 * of a PKCS #8 Ed25519 key). Online matches are off while either is missing or cannot be used, and nothing else of the site is
 * touched by it. A failure names only the reason, never a value.
 */
export const readMatchTicketConfig = (env: Pick<Env, 'MATCH_SERVER_URL' | 'MATCH_TICKET_PRIVATE_KEY'>) => {
    if (!env.MATCH_SERVER_URL || !env.MATCH_TICKET_PRIVATE_KEY) return { ok: false as const, reason: 'match_server_missing' as const }
    const key = readSigningKey(env.MATCH_TICKET_PRIVATE_KEY)
    if (!isServerUrl(env.MATCH_SERVER_URL) || !key) return { ok: false as const, reason: 'match_server_invalid' as const }
    return { ok: true as const, url: env.MATCH_SERVER_URL, key }
}

/**
 * Signs who a player is for the match server, which has no accounts of its own. The ticket reads `<claims>.<signature>`, both in
 * URL-safe base64 without padding, and the signature covers the claims as they are written there. The claims are `TicketClaims` of
 * the `rbms-match` crate; `contract/match/ticket.json` holds one that both sides are tested against.
 */
export const signMatchTicket = ({ key, player, now, jti }: { key: KeyObject; player: { id: string; name: string }; now: number; jti: string }) => {
    const iat = Math.floor(now / MS_PER_SECOND)
    const claims = { v: MATCH_TICKET_VERSION, sub: player.id, name: player.name, iat, exp: iat + MATCH_TICKET_LIFETIME_S, jti }
    const body = Buffer.from(JSON.stringify(claims)).toString('base64url')
    return `${body}.${sign(null, Buffer.from(body), key).toString('base64url')}`
}

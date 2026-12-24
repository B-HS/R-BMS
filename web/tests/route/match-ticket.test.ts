import { beforeEach, describe, expect, test } from 'bun:test'
import { createPublicKey, verify } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import type { AuthUser } from '@server/lib/auth-context'
import { parseEnv } from '@server/lib/env'
import { RATE_LIMIT, resetRateLimits } from '@server/lib/with-rate-limit'
import { createMatchTicketRoute } from '@server/route/match'
import { MATCH_TICKET_LIFETIME_S, readMatchTicketConfig, signMatchTicket } from '@server/service/domain/match/match-ticket'
import { getServerInfo } from '@server/service/domain/system/capabilities'

type Golden = { private_key: string; claims: { sub: string; name: string; iat: number; jti: string }; ticket: string }

const golden = JSON.parse(readFileSync(join(import.meta.dir, '../../../contract/match/ticket.json'), 'utf8')) as Golden
const URL_TEXT = 'wss://match.example.com/ws'
const ENV = { MATCH_SERVER_URL: URL_TEXT, MATCH_TICKET_PRIVATE_KEY: golden.private_key }
const RIN: AuthUser = { id: 'user-rin', loginId: 'rin', name: 'RIN', role: 'user' }

const routeWith = (source: Record<string, string>, user: AuthUser = RIN) =>
    createMatchTicketRoute(
        () => ({ authService: { resolveApiTokenUser: async (token) => (token === 'token-rin' ? user : null) } }),
        () => parseEnv(source),
    )

const post = (token?: string) =>
    new Request('http://localhost:3000/api/match/ticket', { method: 'POST', headers: token ? { authorization: `Bearer ${token}` } : {} })

const readClaims = (ticket: string) => JSON.parse(Buffer.from(ticket.split('.')[0], 'base64url').toString()) as Record<string, unknown>

const signingKey = () => {
    const config = readMatchTicketConfig(ENV)
    if (!config.ok) throw new Error(config.reason)
    return config.key
}

beforeEach(() => resetRateLimits())

describe('대전 입장권', () => {
    test('대전 서버와 함께 쓰는 본보기와 같은 입장권을 만든다', () => {
        const { sub, name, iat, jti } = golden.claims
        expect(signMatchTicket({ key: signingKey(), player: { id: sub, name }, now: iat * 1000, jti })).toBe(golden.ticket)
    })

    test('로그인한 사람에게 입장권과 서버 주소를 준다', async () => {
        const response = await routeWith(ENV)(post('token-rin'), undefined)
        const body = (await response.json()) as { ticket: string; url: string }
        const claims = readClaims(body.ticket)
        const [signed, signature] = body.ticket.split('.')
        expect(response.status).toBe(200)
        expect(response.headers.get('cache-control')).toBe('private, no-store')
        expect(body.url).toBe(URL_TEXT)
        expect(claims).toMatchObject({ v: 1, sub: RIN.id, name: 'RIN' })
        expect(Number(claims.exp) - Number(claims.iat)).toBe(MATCH_TICKET_LIFETIME_S)
        expect(verify(null, Buffer.from(signed), createPublicKey(signingKey()), Buffer.from(signature, 'base64url'))).toBe(true)
    })

    test('입장권마다 다른 낱말이 들어가고 이름이 비면 아이디를 쓴다', async () => {
        const route = routeWith(ENV, { ...RIN, name: '' })
        const tickets = await Promise.all([route(post('token-rin'), undefined), route(post('token-rin'), undefined)])
        const claims = await Promise.all(tickets.map(async (response) => readClaims(((await response.json()) as { ticket: string }).ticket)))
        expect(claims[0].jti).not.toBe(claims[1].jti)
        expect(claims[0].name).toBe('rin')
    })

    test('토큰이 없거나 틀리면 401 이다', async () => {
        const answers = await Promise.all([routeWith(ENV)(post(), undefined), routeWith(ENV)(post('other'), undefined)])
        expect(answers.map((response) => response.status)).toEqual([401, 401])
    })

    test('1분에 받을 수 있는 수를 넘으면 429 이다', async () => {
        const route = routeWith(ENV)
        for (let count = 0; count < RATE_LIMIT.MATCH_TICKET.limit; count += 1) await route(post('token-rin'), undefined)
        expect((await route(post('token-rin'), undefined)).status).toBe(429)
    })
})

describe('대전 서버 설정', () => {
    test('비어 있으면 꺼져 있고 나머지 기능은 그대로다', async () => {
        const info = getServerInfo(parseEnv({ MATCH_SERVER_URL: '', MATCH_TICKET_PRIVATE_KEY: '' }))
        expect(info.capabilities).toMatchObject({ online_match: false, ranking: true })
        expect((await routeWith({})(post('token-rin'), undefined)).status).toBe(503)
    })

    test('둘 다 있으면 켜진다', () => {
        expect(getServerInfo(parseEnv(ENV)).capabilities.online_match).toBe(true)
    })

    test('쓸 수 없는 키나 암호화하지 않는 주소는 켜지 않는다', () => {
        const isOn = (source: Record<string, string>) => readMatchTicketConfig(parseEnv({ ...ENV, ...source })).ok
        expect(isOn({ MATCH_TICKET_PRIVATE_KEY: 'AQEB' })).toBe(false)
        expect(isOn({ MATCH_SERVER_URL: 'ws://match.example.com/ws' })).toBe(false)
        expect(isOn({ MATCH_SERVER_URL: 'match.example.com' })).toBe(false)
        expect(isOn({ MATCH_SERVER_URL: 'ws://127.0.0.1:8080/ws' })).toBe(true)
    })
})

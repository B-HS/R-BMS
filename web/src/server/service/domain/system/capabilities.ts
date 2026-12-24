import { getEnv, type Env } from '@server/lib/env'
import { readMatchTicketConfig } from '@server/service/domain/match/match-ticket'
import type { ServerCapabilitiesOutput, ServerInfoOutput } from '@server/dto/system'

const COMMIT_SHORT_LENGTH = 7

export const SERVER_NAME = 'rbms-ir'
export const SERVER_VERSION = '0.1.0'
export const IR_COMPAT = 'superset-1'
export const IR_API_VERSION = 1

const SERVER_CAPABILITIES: Omit<ServerCapabilitiesOutput, 'online_match'> = {
    ranking: true,
    player_best: true,
    rivals: true,
    courses: true,
    replays: true,
    tables: true,
    settings_sync: true,
    folders: true,
    accounts: true,
    lr2ir_compat: false,
    traces: true,
}

export const getServerInfo = (env: Env = getEnv()): ServerInfoOutput => ({
    name: SERVER_NAME,
    version: env.SERVER_VERSION ?? SERVER_VERSION,
    ir_compat: IR_COMPAT,
    capabilities: { ...SERVER_CAPABILITIES, online_match: readMatchTicketConfig(env).ok },
})

export const getVersionInfo = (env: Env = getEnv()) => ({
    api_version: IR_API_VERSION,
    server: env.SERVER_VERSION ?? SERVER_VERSION,
    commit: env.SERVER_COMMIT ?? env.VERCEL_GIT_COMMIT_SHA?.slice(0, COMMIT_SHORT_LENGTH) ?? null,
})

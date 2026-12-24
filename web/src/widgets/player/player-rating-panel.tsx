'use client'

import { useState, type FC } from 'react'
import { useTranslations } from 'next-intl'
import { DashboardPanel } from '@features/dashboard/dashboard-panel'
import { DashboardPanelEmpty } from '@features/dashboard/dashboard-panel-empty'
import { DashboardPanelError } from '@features/dashboard/dashboard-panel-error'
import { DashboardPanelLoading } from '@features/dashboard/dashboard-panel-loading'
import { RatingChartRow } from '@features/rating/rating-chart-row'
import { StatTile } from '@features/shell/stat-tile'
import { usePlayerRating } from '@entities/player.query'
import type { RatingCandidate } from '@entities/player.type'
import { CLEAR_LAMP_LABEL } from '@shared/constants/clear-lamp'
import { formatRating } from '@shared/lib/format'
import { ToggleGroup, ToggleGroupItem } from '@shared/ui/toggle-group'

const RATING_VIEW = { COUNTED: 'counted', CANDIDATES: 'candidates' } as const

type RatingView = (typeof RATING_VIEW)[keyof typeof RATING_VIEW]

const formatSigned = (points: number) => (points > 0 ? `+${formatRating(points)}` : formatRating(points))

export const PlayerRatingPanel: FC<{ playerId: string }> = ({ playerId }) => {
    const [view, setView] = useState<RatingView>(RATING_VIEW.COUNTED)
    const t = useTranslations('browse.player.rating')
    const { data, isLoading, isError, isFetching, refetch } = usePlayerRating(playerId)

    if (isLoading)
        return (
            <DashboardPanel title={t('title')}>
                <DashboardPanelLoading label={t('loading')} />
            </DashboardPanel>
        )

    if (isError || !data)
        return (
            <DashboardPanel title={t('title')}>
                <DashboardPanelError message={t('loadError')} isRetrying={isFetching} onRetry={() => void refetch()} />
            </DashboardPanel>
        )

    if (data.counted_charts === 0)
        return (
            <DashboardPanel title={t('title')}>
                <DashboardPanelEmpty message={t('empty')} />
            </DashboardPanel>
        )

    const handleViewChange = (value: string) => {
        const next = Object.values(RATING_VIEW).find((candidate) => candidate === value)
        if (next) setView(next)
    }

    const stepLabelOf = ({ step }: RatingCandidate) => {
        if (step.kind === 'rank') return t('stepRank', { rank: step.rank })
        return step.lamp === 'FullCombo' ? t('stepFullCombo') : t('stepLamp', { lamp: CLEAR_LAMP_LABEL[step.lamp] })
    }

    const viewToggle = (
        <ToggleGroup type='single' variant='outline' size='sm' spacing={0} aria-label={t('viewLabel')} value={view} onValueChange={handleViewChange}>
            <ToggleGroupItem value={RATING_VIEW.COUNTED} className='px-2 text-xs'>
                {t('countedTab')}
            </ToggleGroupItem>
            <ToggleGroupItem value={RATING_VIEW.CANDIDATES} className='px-2 text-xs'>
                {t('candidatesTab')}
            </ToggleGroupItem>
        </ToggleGroup>
    )

    return (
        <>
            <div className='grid grid-cols-2 gap-px md:grid-cols-3'>
                <StatTile
                    label={t('title')}
                    value={formatRating(data.total)}
                    hint={
                        data.counted_charts < data.chart_limit
                            ? t('totalHintPartial', { limit: data.chart_limit, counted: data.counted_charts })
                            : t('totalHint', { limit: data.chart_limit })
                    }
                />
                <StatTile label={t('average')} value={`★${formatRating(data.average)}`} hint={t('averageHint')} />
                <StatTile label={t('normalTotal')} value={formatRating(data.normal_total)} hint={t('normalTotalHint')} />
            </div>
            <DashboardPanel
                title={view === RATING_VIEW.COUNTED ? t('countedTab') : t('candidatesTab')}
                actions={viewToggle}
                bodyClassName='px-0 pb-0'>
                {view === RATING_VIEW.COUNTED && (
                    <ul aria-label={t('countedLabel')} className='border-border flex max-h-96 flex-col overflow-y-auto border-t'>
                        {data.entries.map((entry) => (
                            <RatingChartRow
                                key={entry.md5}
                                md5={entry.md5}
                                level={entry.level}
                                title={entry.title}
                                artist={entry.artist}
                                best={entry.best}
                                emptyLabel={t('unplayed')}
                                points={formatRating(entry.points.total)}
                                detail={t('breakdown', {
                                    level: entry.points.level,
                                    score: formatSigned(entry.points.score),
                                    lamp: formatSigned(entry.points.lamp),
                                })}
                            />
                        ))}
                    </ul>
                )}
                {view === RATING_VIEW.CANDIDATES && data.candidates.length === 0 && <DashboardPanelEmpty message={t('candidatesEmpty')} />}
                {view === RATING_VIEW.CANDIDATES && data.candidates.length > 0 && (
                    <ul aria-label={t('candidatesLabel')} className='border-border flex max-h-96 flex-col overflow-y-auto border-t'>
                        {data.candidates.map((candidate) => (
                            <RatingChartRow
                                key={candidate.md5}
                                md5={candidate.md5}
                                level={candidate.level}
                                title={candidate.title}
                                artist={candidate.artist}
                                best={candidate.best}
                                emptyLabel={t('unplayed')}
                                points={formatSigned(candidate.gain)}
                                detail={stepLabelOf(candidate)}
                            />
                        ))}
                    </ul>
                )}
                <p className='text-muted-foreground px-3 py-2 text-xs'>{t('note')}</p>
            </DashboardPanel>
        </>
    )
}

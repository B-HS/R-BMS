//! Fixed words of the screen that sums up a day of play, by language.

rbms_model::translations! {
    /// Words of the screen that sums up a day of play.
    pub(crate) enum TodayText {
        Today => ("TODAY", "오늘 친 기록", "今日の記録"),
        AnotherDay => ("THAT DAY", "그날 친 기록", "この日の記録"),
        /// The year, the month, the day and the day of the week.
        Date => ("{0}/{1}/{2} {3}", "{0}년 {1}월 {2}일 {3}", "{0}年{1}月{2}日 {3}"),
        Sunday => ("SUNDAY", "일요일", "日曜日"),
        Monday => ("MONDAY", "월요일", "月曜日"),
        Tuesday => ("TUESDAY", "화요일", "火曜日"),
        Wednesday => ("WEDNESDAY", "수요일", "水曜日"),
        Thursday => ("THURSDAY", "목요일", "木曜日"),
        Friday => ("FRIDAY", "금요일", "金曜日"),
        Saturday => ("SATURDAY", "토요일", "土曜日"),
        Plays => ("PLAYS", "판", "プレイ数"),
        Notes => ("NOTES HIT", "친 노트", "叩いたノーツ"),
        PlayTime => ("PLAY TIME", "플레이 시간", "プレイ時間"),
        Clears => ("CLEARS", "클리어", "クリア"),
        LampsUp => ("LAMPS UP", "오른 램프", "更新したランプ"),
        ScoresUp => ("SCORES UP", "오른 점수", "更新したスコア"),
        Minutes => ("{0} MIN", "{0}분", "{0}分"),
        HoursAndMinutes => ("{0} H {1} MIN", "{0}시간 {1}분", "{0}時間{1}分"),
        FirstScore => ("FIRST", "첫 기록", "初記録"),
        NothingPlayed => ("NOTHING PLAYED YET", "아직 친 기록이 없습니다", "まだ記録がありません"),
        NothingRaised => ("NONE YET", "아직 없습니다", "まだありません"),
        NotRead => ("the day's records were not read: {0}", "그날의 기록을 읽지 못했습니다: {0}", "この日の記録を読み込めませんでした: {0}"),
        Keys => (
            "LEFT RIGHT OTHER DAY   UP DOWN SCROLL   ESC BACK",
            "LEFT RIGHT 다른 날   UP DOWN 목록 넘기기   ESC 뒤로",
            "LEFT RIGHT 別の日   UP DOWN スクロール   ESC 戻る",
        ),
    }
}

#[cfg(test)]
mod tests {
    use rbms_model::translations::catalog_problems;

    use super::*;

    #[test]
    fn every_entry_is_written_in_every_language() {
        assert_eq!(catalog_problems(TodayText::ALL), Vec::<String>::new());
    }
}

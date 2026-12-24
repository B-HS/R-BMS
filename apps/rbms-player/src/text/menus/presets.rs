//! Fixed words of the screen the sets of play settings are kept on, by language.

rbms_model::translations! {
    /// Words of the screen the sets of play settings are kept on.
    pub(crate) enum PresetText {
        Title => ("PRESETS", "프리셋", "プリセット"),
        /// The set that holds the settings a player had before making any.
        Default => ("DEFAULT", "기본", "標準"),
        /// A set without a name, by its place in the list.
        Unnamed => ("PRESET {0}", "프리셋 {0}", "プリセット{0}"),
        /// What stands beside the set in use, and beside the one for the charts no set is for.
        InUse => ("IN USE", "사용 중", "使用中"),
        Rest => ("FOR THE REST", "나머지 차트", "その他の譜面"),
        /// What a set is for, on its line of the list.
        ByHand => ("BY HAND ONLY", "직접 고를 때만", "手動のみ"),
        /// The figures of a range, with an end left out when it is open.
        From => ("{0}+", "{0} 이상", "{0}以上"),
        UpTo => ("UP TO {0}", "{0} 이하", "{0}以下"),
        Between => ("{0} - {1}"),
        Bpm => ("BPM"),
        Level => ("LEVEL", "레벨", "レベル"),
        /// The headings and the rows of the set under the cursor.
        Conditions => ("PICKED FOR", "자동으로 고를 차트", "自動で選ぶ譜面"),
        Settings => ("SETTINGS", "설정값", "設定値"),
        Name => ("NAME", "이름", "名前"),
        Keys => ("KEYS", "키 모드", "キーモード"),
        BpmFrom => ("BPM FROM", "BPM 최소", "BPM 下限"),
        BpmTo => ("BPM TO", "BPM 최대", "BPM 上限"),
        LevelFrom => ("LEVEL FROM", "레벨 최소", "レベル 下限"),
        LevelTo => ("LEVEL TO", "레벨 최대", "レベル 上限"),
        Any => ("ANY", "모두", "すべて"),
        /// What is said of the default set in place of its conditions.
        DefaultHelp => (
            "THE SETTINGS YOU HAD BEFORE MAKING A PRESET",
            "프리셋을 만들기 전부터 쓰던 설정입니다",
            "プリセットを作る前から使っている設定です",
        ),
        /// What is said under the list, and under the settings.
        Order => (
            "THE FIRST PRESET THAT FITS A CHART IS USED FOR IT",
            "위에서부터 처음 맞는 프리셋을 씁니다",
            "上から順に、最初に合うプリセットを使います",
        ),
        HowToChange => (
            "WHILE A PRESET IS IN USE, WHAT YOU CHANGE ANYWHERE IS KEPT IN IT",
            "사용 중인 프리셋에는 어느 화면에서 바꾼 값이든 그대로 남습니다",
            "使用中のプリセットには、どの画面で変えた値も残ります",
        ),
        ListKeys => (
            "ENTER USE   RIGHT EDIT   N NEW   DEL DELETE   PGUP PGDN ORDER   C COPY CODE   V ADD FROM CODE   ESC SAVE",
            "ENTER 사용   RIGHT 조건 편집   N 새로 만들기   DEL 삭제   PGUP PGDN 순서   C 코드 복사   V 코드로 추가   ESC 저장",
            "ENTER 使用   RIGHT 条件を編集   N 新規   DEL 削除   PGUP PGDN 順番   C コードをコピー   V コードから追加   ESC 保存",
        ),
        EditKeys => (
            "UP DOWN MOVE   LEFT RIGHT CHANGE   SHIFT x10   ENTER TYPE THE NAME   0 ANY   ESC BACK TO THE LIST",
            "UP DOWN 이동   LEFT RIGHT 변경   SHIFT x10   ENTER 이름 입력   0 모두   ESC 목록으로",
            "UP DOWN 移動   LEFT RIGHT 変更   SHIFT x10   ENTER 名前を入力   0 すべて   ESC リストへ",
        ),
        NameKeys => ("ENTER SET   ESC CANCEL", "ENTER 정하기   ESC 취소", "ENTER 決定   ESC キャンセル"),
        /// What the screen answers.
        DeleteAgain => (
            "PRESS DEL AGAIN TO DELETE {0}",
            "{0} 프리셋을 지우려면 DEL을 한 번 더 누르세요",
            "「{0}」を削除するにはもう一度DELを押してください",
        ),
        Deleted => ("{0} DELETED", "{0} 프리셋을 지웠습니다", "「{0}」を削除しました"),
        Copied => ("CODE OF {0} COPIED", "{0} 프리셋의 코드를 복사했습니다", "「{0}」のコードをコピーしました"),
        Added => ("{0} ADDED", "{0} 프리셋을 추가했습니다", "「{0}」を追加しました"),
        Full => ("NO ROOM FOR ANOTHER PRESET", "프리셋을 더 만들 수 없습니다", "これ以上プリセットを作れません"),
        NotACode => (
            "THERE IS NO PRESET CODE ON THE CLIPBOARD",
            "클립보드에 프리셋 코드가 없습니다",
            "クリップボードにプリセットのコードがありません",
        ),
        Damaged => (
            "THE CODE IS DAMAGED - COPY ALL OF IT",
            "코드가 온전하지 않습니다. 처음부터 끝까지 복사해 주세요",
            "コードが壊れています。最後までコピーしてください",
        ),
    }
}

#[cfg(test)]
mod tests {
    use rbms_model::translations::catalog_problems;

    use super::*;

    #[test]
    fn every_entry_is_written_in_every_language() {
        assert_eq!(catalog_problems(PresetText::ALL), Vec::<String>::new());
    }
}

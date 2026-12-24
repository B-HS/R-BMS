//! Fixed words of the screen that finds a setting by its name, by language.

rbms_model::translations! {
    /// Words of the screen that finds a setting by its name.
    pub(crate) enum SettingSearchText {
        Title => ("FIND A SETTING", "설정 검색", "設定検索"),
        /// What stands in the box before anything is typed.
        Prompt => (
            "TYPE PART OF A NAME, LIKE COVER OR OFFSET",
            "커버, 오프셋처럼 이름의 일부를 입력하세요",
            "カバー、オフセットなど名前の一部を入力してください",
        ),
        Found => ("{0} FOUND", "{0}개", "{0}件"),
        NothingFound => ("NO SETTING IS CALLED THAT", "그런 이름의 설정이 없습니다", "その名前の設定はありません"),
        /// The screens a setting is found on.
        OnSettings => ("SETTINGS", "설정", "設定"),
        OnPlay => ("PLAY", "플레이", "プレー"),
        OnSkin => ("SKIN", "스킨", "スキン"),
        Keys => (
            "TYPE TO FIND   UP DOWN MOVE   ENTER GO TO THE ROW   ESC CLOSE",
            "글자를 입력하면 바로 찾습니다   UP DOWN 이동   ENTER 그 줄로 이동   ESC 닫기",
            "入力するとすぐに検索します   UP DOWN 移動   ENTER その行へ   ESC 閉じる",
        ),
    }
}

#[cfg(test)]
mod tests {
    use rbms_model::translations::catalog_problems;

    use super::*;

    #[test]
    fn every_entry_is_written_in_every_language() {
        assert_eq!(catalog_problems(SettingSearchText::ALL), Vec::<String>::new());
    }
}

//! Fixed words of ONLINE MATCH, by language: its screens, and what the match server is said to have
//! answered.
//!
//! The names of players and charts are data and stay as they come.

rbms_model::translations! {
    /// What is said of the connection and of what the server answered.
    pub(crate) enum OnlineNoticeText {
        SignIn => (
            "log in on the NETWORK tab of the settings to play online",
            "온라인 대전을 하려면 설정의 네트워크 탭에서 로그인하세요",
            "オンライン対戦には設定のネットワークタブでログインしてください",
        ),
        NoServer => (
            "this score server has no match server",
            "이 점수 서버에는 대전 서버가 없습니다",
            "このスコアサーバーには対戦サーバーがありません",
        ),
        Unreachable => (
            "the match server cannot be reached",
            "대전 서버에 연결할 수 없습니다",
            "対戦サーバーに接続できません",
        ),
        BadTicket => ("the match server did not accept the login", "대전 서버가 로그인을 받아들이지 않았습니다", "対戦サーバーがログインを受け付けませんでした"),
        UpdateNeeded => (
            "update the app to play online",
            "온라인 대전을 하려면 앱을 업데이트하세요",
            "オンライン対戦にはアプリの更新が必要です",
        ),
        DifferentVersion => (
            "the room plays on another version of the app",
            "방의 앱 버전이 다릅니다",
            "ルームのアプリのバージョンが違います",
        ),
        AlreadyConnected => (
            "this account is playing online somewhere else",
            "이 계정이 다른 곳에서 온라인 대전 중입니다",
            "このアカウントは別の場所でオンライン対戦中です",
        ),
        NoSuchRoom => ("there is no such room", "그런 방이 없습니다", "そのルームはありません"),
        RoomFull => ("the room is full", "방이 가득 찼습니다", "ルームが満員です"),
        PutOut => ("the host put you out of the room", "방장이 내보냈습니다", "ホストに退出させられました"),
        NotTheHost => ("only the host can do that", "방장만 할 수 있습니다", "ホストだけができます"),
        NotNow => ("that cannot be done now", "지금은 할 수 없습니다", "今はできません"),
        TooManyTries => ("too many tries, wait a minute", "시도가 너무 많습니다. 1분 뒤에 다시 하세요", "試行が多すぎます。1分後にやり直してください"),
        ServerFull => ("the match server is full", "대전 서버가 가득 찼습니다", "対戦サーバーが満員です"),
        Draining => (
            "the match server restarts soon and takes no new rooms",
            "대전 서버가 곧 다시 시작되어 새 방을 받지 않습니다",
            "対戦サーバーがまもなく再起動するため、新しいルームは作れません",
        ),
        NotDone => ("the match server could not do that", "대전 서버가 처리하지 못했습니다", "対戦サーバーが処理できませんでした"),
        NotEnoughPlayers => (
            "the song did not start: too few players could load it",
            "차트를 불러온 사람이 모자라 시작하지 못했습니다",
            "譜面を読み込めた人が足りず、開始できませんでした",
        ),
        ChartsDiffer => (
            "the song did not start: the players' charts are not the same",
            "서로의 차트가 달라 시작하지 못했습니다",
            "プレイヤーの譜面が一致せず、開始できませんでした",
        ),
        NothingInCommon => (
            "no chart in common, looking for other players",
            "함께 가진 차트가 없어 다른 상대를 찾습니다",
            "共通の譜面がないため、別の相手を探します",
        ),
        EveryoneLeft => ("everyone else has left", "다른 사람이 모두 나갔습니다", "ほかの全員が退出しました"),
        ChartCannotBePlayedOnline => (
            "this chart cannot be played online",
            "이 차트로는 온라인 대전을 할 수 없습니다",
            "この譜面ではオンライン対戦ができません",
        ),
        ChartPicked => ("picked for the room: {0}", "방에 고른 곡: {0}", "ルームの曲に選択: {0}"),
        HostPicks => (
            "the host picks the song - {0} goes back to the room",
            "곡은 방장이 고릅니다 - {0} 키로 방에 돌아갑니다",
            "曲はホストが選びます - {0}キーでルームに戻ります",
        ),
        BusyWithAMatch => (
            "leave the match first - {0} opens it",
            "먼저 대전에서 나가세요 - {0} 키로 엽니다",
            "先に対戦から退出してください - {0}キーで開きます",
        ),
        CodeCopied => ("room code copied: {0}", "방 코드를 복사했습니다: {0}", "ルームコードをコピーしました: {0}"),
        NotACode => ("a room code is 6 characters", "방 코드는 6글자입니다", "ルームコードは6文字です"),
        NoOneCanStart => (
            "two or more players must be ready",
            "두 명 이상이 준비해야 시작할 수 있습니다",
            "2人以上の準備が必要です",
        ),
        ChartNotInAnyTable => (
            "no table or folder of yours lists it, look for it by its title: {0}",
            "내 난이도표와 폴더에 없습니다. 제목으로 찾아보세요: {0}",
            "自分の難易度表やフォルダにありません。タイトルで探してください: {0}",
        ),
    }
}

rbms_model::translations! {
    /// Words of the ONLINE MATCH screen, of the panel over a song and of the line over the song list.
    pub(crate) enum OnlineText {
        Title => ("ONLINE MATCH", "온라인 대전", "オンライン対戦"),
        Connecting => ("CONNECTING", "연결 중", "接続中"),
        Reconnecting => ("RECONNECTING", "다시 연결 중", "再接続中"),
        Offline => ("NOT CONNECTED", "연결 안 됨", "未接続"),
        Counts => ("{0} ONLINE   {1} WAITING   {2} MS", "접속 {0}명   대기 {1}명   {2} MS", "接続{0}人   待機{1}人   {2} MS"),
        TryAgain => ("CONNECT AGAIN", "다시 연결", "再接続"),

        RandomMatch => ("RANDOM MATCH", "랜덤 매칭", "ランダムマッチ"),
        RandomMatchNote => (
            "Songs come from the list you have open, if the others have them too.",
            "지금 열어 둔 목록에서 상대도 가진 곡으로 진행합니다.",
            "開いているリストから、相手も持っている曲で対戦します。",
        ),
        ScratchAutoNote => (
            "SCRATCH AUTO is on: you meet players who use it too.",
            "SCRATCH AUTO가 켜져 있어 함께 켠 상대와 만납니다.",
            "SCRATCH AUTOがオンのため、同じくオンの相手と対戦します。",
        ),
        MakePublicRoom => ("MAKE A PUBLIC ROOM", "공개 방 만들기", "公開ルームを作る"),
        MakePublicRoomNote => ("Anyone can see it in the list and come in.", "목록에 보이고 누구나 들어올 수 있습니다.", "一覧に表示され、誰でも入れます。"),
        MakePrivateRoom => ("MAKE A PRIVATE ROOM", "비공개 방 만들기", "非公開ルームを作る"),
        MakePrivateRoomNote => ("Only players you give the code to can come in.", "코드를 받은 사람만 들어올 수 있습니다.", "コードを教えた人だけが入れます。"),
        EnterCode => ("ENTER BY CODE", "코드로 들어가기", "コードで入る"),
        EnterCodeNote => ("Type the six characters or press CTRL+V.", "여섯 글자를 입력하거나 CTRL+V를 누르세요.", "6文字を入力するかCTRL+Vを押してください。"),
        PublicRooms => ("PUBLIC ROOMS  {0}", "공개 방  {0}", "公開ルーム  {0}"),
        NoPublicRooms => ("No room is open now.", "지금 열린 방이 없습니다.", "今開いているルームはありません。"),
        Playing => ("PLAYING", "플레이 중", "プレー中"),
        RoomChoosing => ("CHOOSING", "선곡 중", "選曲中"),
        LobbyKeys => (
            "UP DOWN MOVE   LEFT RIGHT CHANGE   ENTER SELECT   R REFRESH   ESC SONG LIST",
            "UP DOWN 이동   LEFT RIGHT 변경   ENTER 선택   R 새로고침   ESC 선곡으로",
            "UP DOWN 移動   LEFT RIGHT 変更   ENTER 選択   R 更新   ESC 選曲へ",
        ),

        Looking => ("LOOKING FOR PLAYERS", "상대를 찾는 중", "対戦相手を探しています"),
        LookingNote => (
            "The song list can be used meanwhile. You come back when players are found.",
            "기다리는 동안 선곡 화면을 둘러봐도 됩니다. 상대가 정해지면 돌아옵니다.",
            "待っている間に選曲画面を見られます。相手が決まると戻ります。",
        ),
        StopLooking => ("STOP LOOKING", "그만 찾기", "探すのをやめる"),
        QueueKeys => ("{0} SONG LIST   ESC STOP LOOKING", "{0} 선곡 화면   ESC 그만 찾기", "{0} 選曲画面   ESC 探すのをやめる"),

        Room => ("ROOM  {0}", "방  {0}", "ルーム  {0}"),
        RandomRoom => ("RANDOM MATCH", "랜덤 매칭", "ランダムマッチ"),
        ThisSong => ("SONG", "이번 곡", "今回の曲"),
        SongOf => ("{0} PICKS", "{0} 님이 고릅니다", "{0} が選びます"),
        NoSongYet => ("No song yet.", "아직 고른 곡이 없습니다.", "まだ曲が選ばれていません。"),
        FindingSong => ("Finding a song everyone has.", "모두 가진 곡을 찾는 중입니다.", "全員が持っている曲を探しています。"),
        Players => ("PLAYERS  {0} / {1}", "참가자  {0} / {1}", "参加者  {0} / {1}"),
        Host => ("HOST", "방장", "ホスト"),
        You => ("YOU", "나", "自分"),
        Ready => ("READY", "준비 완료", "準備完了"),
        NotReady => ("NOT READY", "준비 전", "準備前"),
        HasTheChart => ("HAS THE CHART", "차트 있음", "譜面あり"),
        MissingTheChart => ("NO CHART", "차트 없음", "譜面なし"),
        Downloading => ("DOWNLOADING {0}%", "차트 받는 중 {0}%", "譜面を取得中 {0}%"),
        Away => ("RECONNECTING", "다시 연결 중", "再接続中"),
        LoadingChart => ("LOADING", "불러오는 중", "読み込み中"),
        Loaded => ("LOADED", "불러옴", "読み込み済み"),
        Watching => ("WATCHING", "관전", "観戦"),
        Wins => ("{0} WON", "{0}승", "{0}勝"),
        EmptySeat => ("EMPTY", "빈자리", "空席"),

        Start => ("START", "시작", "開始"),
        StartWithout => ("START WITHOUT {0} WHO ARE NOT READY", "준비 안 된 {0}명 빼고 시작", "準備していない{0}人を除いて開始"),
        StartIn => ("START IN {0}", "{0}초 뒤 시작 가능", "{0}秒後に開始可能"),
        PickASong => ("PICK A SONG", "곡 고르기", "曲を選ぶ"),
        GetReady => ("GET READY", "준비", "準備する"),
        NotReadyAfterAll => ("CANCEL READY", "준비 취소", "準備を取り消す"),
        GetTheChart => ("GET THE CHART", "차트 받기 안내", "譜面の入手方法"),
        CopyCode => ("COPY THE CODE", "코드 복사", "コードをコピー"),
        LeaveRoom => ("LEAVE THE ROOM", "방 나가기", "ルームを出る"),
        LeaveForSure => ("PRESS AGAIN TO LEAVE", "한 번 더 누르면 나갑니다", "もう一度押すと退出します"),
        PutOut => ("DELETE: PUT OUT", "DELETE 내보내기", "DELETE 退出させる"),
        PutOutForSure => ("DELETE AGAIN: PUT OUT", "DELETE 한 번 더: 내보내기", "DELETE をもう一度: 退出させる"),

        Rules => ("RULES", "방 규칙", "ルール"),
        LnMode => ("LN MODE"),
        JudgeRule => ("JUDGE RULE"),
        ScratchAuto => ("SCRATCH AUTO"),
        Arrangement => ("RANDOM"),
        ArrangementOwn => ("EACH THEIR OWN", "각자 따로", "各自ばらばら"),
        ArrangementShared => ("SAME FOR ALL", "모두 같게", "全員同じ"),
        Allowed => ("ALLOWED", "쓸 수 있음", "使用可"),
        NotAllowed => ("NOT ALLOWED", "쓸 수 없음", "使用不可"),
        Seats => ("SEATS", "인원", "人数"),
        OwnSettingsNote => (
            "The gauge, HI-SPEED, covers and skin stay your own.",
            "게이지, HI-SPEED, 레인 커버, 스킨은 각자 쓰던 그대로입니다.",
            "ゲージ、HI-SPEED、レーンカバー、スキンは各自の設定のままです。",
        ),
        RoomKeys => (
            "UP DOWN MOVE   LEFT RIGHT CHANGE   ENTER SELECT   C COPY CODE   {0} SONG LIST   ESC TWICE LEAVE",
            "UP DOWN 이동   LEFT RIGHT 변경   ENTER 선택   C 코드 복사   {0} 선곡 화면   ESC 두 번 나가기",
            "UP DOWN 移動   LEFT RIGHT 変更   ENTER 選択   C コードをコピー   {0} 選曲画面   ESC 2回 退出",
        ),
        RandomRoomKeys => ("ESC TWICE LEAVE", "ESC 두 번 나가기", "ESC 2回 退出"),
        NextIn => ("NEXT IN {0}", "{0}초 뒤 진행", "{0}秒後に進行"),

        Standings => ("STANDINGS", "순위", "順位"),
        Result => ("RESULT", "결과", "結果"),
        ResultKeys => ("ENTER BACK TO THE ROOM", "ENTER 방으로", "ENTER ルームへ"),
        ExScore => ("EX SCORE"),
        Behind => ("BEHIND", "1위와 차이", "1位との差"),
        Rate => ("RATE"),
        BadPoor => ("BP"),
        MaxCombo => ("MAX COMBO"),
        GaveUp => ("GAVE UP", "포기", "リタイア"),
        LostConnection => ("DISCONNECTED", "연결 끊김", "切断"),
        FinishedSong => ("FINISHED", "완주", "完走"),
        WaitingForOthers => ("WAITING FOR THE OTHERS", "다른 사람을 기다리는 중", "ほかの人を待っています"),
        StartsTogether => ("Everyone starts at the same moment.", "모두 준비되면 같은 순간에 시작합니다.", "全員がそろうと同時に始まります。"),

        StripRoom => ("ROOM {0}   {1}/{2}   {3}", "방 {0}   {1}/{2}   {3}", "ルーム {0}   {1}/{2}   {3}"),
        StripPick => ("ENTER PICKS THE SONG FOR THE ROOM   {0} BACK", "ENTER 방의 곡으로 고르기   {0} 돌아가기", "ENTER ルームの曲に選択   {0} 戻る"),
        StripQueue => ("LOOKING FOR PLAYERS {0}   {1}", "상대를 찾는 중 {0}   {1}", "対戦相手を探しています {0}   {1}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rbms_model::translations::catalog_problems;

    #[test]
    fn every_entry_is_written_in_every_language() {
        assert_eq!(catalog_problems(OnlineNoticeText::ALL), Vec::<String>::new());
        assert_eq!(catalog_problems(OnlineText::ALL), Vec::<String>::new());
    }
}

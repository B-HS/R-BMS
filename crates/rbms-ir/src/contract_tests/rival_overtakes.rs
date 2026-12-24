//! The call a client makes for the charts its rivals took from it, against the mock server.

use super::*;

/// The answer the web server gives, as its own tests check it
/// (`contract/server-responses/rival-overtakes.json`), asked for with the token.
#[test]
fn the_overtakes_are_asked_for_with_the_token_and_read_as_the_server_sends_them() {
    let server = TestServer::spawn(vec![ok(include_str!("../../../../contract/server-responses/rival-overtakes.json"))]);
    let list = server.client_with_token(TOKEN).rival_overtakes(&player()).expect("the overtakes read");
    let captured = server.next_request();
    assert_eq!(request_line(&captured), "GET /players/gkn/rival-overtakes HTTP/1.1");
    assert_authorized(&captured);
    let overtake = &list.overtakes[0];
    assert_eq!((overtake.player.name.as_str(), overtake.chart.title.as_str()), ("Friend", "Overtaken [ANOTHER]"));
    assert_eq!((overtake.ex_score, overtake.your_ex_score, overtake.overtaken_at), (1_512, 1_500, 1_797_000_000_000));
}

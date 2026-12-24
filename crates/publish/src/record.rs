//! Keeps track of what was published: gives a tournament and its players their
//! ids, and a new revision whenever something changed.

use op_core::{Known, Player, Published, Tournament};
use sha2::{Digest, Sha256};

use crate::event::{self, Event, Publication};

/// The event as it is to be published now, and the record to keep with the
/// tournament if that has changed.
pub struct Ready {
    pub event: Event,
    pub record: Option<Published>,
}

/// `now` is the time in milliseconds since 1970.
pub fn prepare(all: &[Tournament], index: usize, now: u64) -> Result<Ready, event::Error> {
    let t = &all[index];
    let taken = |id: &str| all[..index].iter().any(|t| t.publication.as_ref().is_some_and(|p| p.id == id));
    // A file opened twice is there twice. The first one stays what it was.
    let last = t.publication.as_ref().filter(|p| event::valid_id(&p.id) && !taken(&p.id));
    if let Some(down) = last.filter(|p| p.withdrawn) {
        let event = Event::withdrawn(&down.id, down.revision, &down.updated_at)?;
        return Ok(Ready { event, record: None });
    }
    let mut next = match last {
        Some(last) => last.clone(),
        None => fresh(t)?,
    };
    next.players = players(t, &mut next);
    next.started = !t.rounds.is_empty();

    let publication = |p: &Published, revision: u64, updated_at: &str| Publication {
        id: p.id.clone(),
        revision,
        updated_at: updated_at.to_owned(),
        player_ids: p.players.iter().map(|k| k.id).collect(),
        hidden: p.hidden.clone(),
    };
    let content = Event::new(t, &publication(&next, 0, ""))?.json();
    next.digest = Sha256::digest(content).iter().map(|b| format!("{b:02x}")).collect();
    if last.is_none_or(|last| last.digest != next.digest) {
        // The time, so that a copy carried on elsewhere does not fall behind;
        // always higher, so that a clock set back does no harm.
        next.revision = (next.revision + 1).max(now);
        next.updated_at = utc(now);
    }
    let event = Event::new(t, &publication(&next, next.revision, &next.updated_at))?;
    Ok(Ready { event, record: (last != Some(&next)).then_some(next) })
}

/// A record under a new id. Who was hidden in a copy stays hidden.
fn fresh(t: &Tournament) -> Result<Published, event::Error> {
    let id = event::new_id().map_err(|_| event::Error::BadId)?;
    Ok(match &t.publication {
        Some(old) => Published { id, revision: 0, digest: String::new(), withdrawn: false, ..old.clone() },
        None => Published { id, next: 1, ..Published::default() },
    })
}

/// Whether the player at each place is published without their name.
pub fn hidden(t: &Tournament) -> Vec<bool> {
    let Some(mut record) = t.publication.clone().filter(|p| !p.hidden.is_empty()) else {
        return vec![false; t.players.len()];
    };
    let now = players(t, &mut record);
    now.iter().map(|k| record.hidden.contains(&k.id)).collect()
}

/// `Tournament::published`, for the results page on the local network, with
/// nothing that says who a hidden player is.
pub fn shared(t: &Tournament) -> serde_json::Value {
    let mut data = t.published();
    for (place, _) in hidden(t).into_iter().enumerate().filter(|(_, hidden)| *hidden) {
        // Named one by one, like there: what is not copied here is not shown.
        data["players"][place] = serde_json::json!({
            "number": place + 1, "name": "—", "title": "", "rating": null, "federation": "", "fideId": null,
        });
    }
    data
}

/// The record with the player at `place` hidden or shown again. Kept with the
/// tournament, it applies to whatever is handed out from then on.
pub fn hide(t: &Tournament, place: usize, hidden: bool) -> Result<Option<Published>, event::Error> {
    if place >= t.players.len() {
        return Ok(None);
    }
    let mut next = match t.publication.as_ref().filter(|p| event::valid_id(&p.id)) {
        Some(last) => last.clone(),
        None => fresh(t)?,
    };
    next.players = players(t, &mut next);
    next.started = !t.rounds.is_empty();
    let id = next.players[place].id;
    if hidden {
        next.hidden.insert(id);
    } else {
        next.hidden.remove(&id);
    }
    Ok(Some(next))
}

/// Takes a published event down: a copy that holds nothing but that, newer than
/// every one before it. What is published afterwards is newer again. `None` for
/// a tournament that never was published.
pub fn withdraw(t: &Tournament, now: u64) -> Option<(Result<Event, event::Error>, Published)> {
    let mut next = t.publication.clone()?;
    if !next.withdrawn {
        next.withdrawn = true;
        next.revision = (next.revision + 1).max(now);
        next.updated_at = utc(now);
        next.digest.clear();
    }
    Some((Event::withdrawn(&next.id, next.revision, &next.updated_at), next))
}

/// Everyone keeps the id they have; who is new gets the next one.
fn players(t: &Tournament, record: &mut Published) -> Vec<Known> {
    let mut old = std::mem::take(&mut record.players);
    let listed = old.len();
    old.append(&mut record.away);
    let mut free: Vec<Option<&Known>> = old.iter().map(Some).collect();
    let mut ids: Vec<Option<u32>> = vec![None; t.players.len()];
    let whole = |k: &Known, p: &Player| k.name == p.name && k.fide_id == p.fide_id && k.birth == p.birth && k.club == p.club;

    // Exactly the same person first, at the same place if there are several.
    for (i, player) in t.players.iter().enumerate() {
        if free.get(i).copied().flatten().is_some_and(|k| whole(k, player)) {
            ids[i] = free[i].take().map(|k| k.id);
        }
    }
    let same: [&dyn Fn(&Known, &Player) -> bool; 3] = [
        &whole,
        &|k, p| p.fide_id.is_some() && k.fide_id == p.fide_id,
        // Two FIDE IDs are two people, whatever they are called.
        &|k, p| k.name == p.name && (k.fide_id.is_none() || p.fide_id.is_none()),
    ];
    for (rule, same) in same.iter().enumerate() {
        for i in 0..ids.len() {
            if ids[i].is_some() {
                continue;
            }
            let player = &t.players[i];
            let mut found = (0..free.len()).filter(|&j| free[j].is_some_and(|k| same(k, player)));
            let Some(first) = found.next() else { continue };
            // Below an exact match, only when there is no doubt who is meant.
            let others = (0..ids.len()).any(|o| o != i && ids[o].is_none() && free[first].is_some_and(|k| same(k, &t.players[o])));
            if rule == 0 || (found.next().is_none() && !others) {
                ids[i] = free[first].take().map(|k| k.id);
            }
        }
    }
    // Once a round is paired nobody changes place, so a corrected name is the
    // same person there.
    if record.started && !t.rounds.is_empty() {
        for (i, id) in ids.iter_mut().enumerate().filter(|(_, id)| id.is_none()) {
            *id = free[..listed].get_mut(i).and_then(Option::take).map(|k| k.id);
        }
    }
    // Someone hidden who is not found again may be among the new ones, under
    // a corrected name for instance. All of those are hidden then: better one
    // too many, which the arbiter sees and can undo, than a name given away.
    let lost = free[..listed].iter().flatten().any(|k| record.hidden.contains(&k.id));
    record.away = free.iter().flatten().filter(|k| record.hidden.contains(&k.id)).map(|k| (*k).clone()).collect();
    t.players
        .iter()
        .zip(ids)
        .map(|(p, id)| {
            let id = id.unwrap_or_else(|| {
                record.next += 1;
                if lost {
                    record.hidden.insert(record.next - 1);
                }
                record.next - 1
            });
            Known { id, name: p.name.clone(), fide_id: p.fide_id, birth: p.birth.clone(), club: p.club.clone() }
        })
        .collect()
}

/// `2026-12-24T07:17:32Z`.
fn utc(ms: u64) -> String {
    let (days, time) = (ms / 86_400_000, ms / 1000 % 86_400);
    // Days since 1 March of the year 0, in cycles of 400 years.
    let z = days + 719_468;
    let (era, day) = (z / 146_097, z % 146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let of_year = day - (365 * year + year / 4 - year / 100);
    let m = (5 * of_year + 2) / 153;
    let (d, month) = (of_year - (153 * m + 2) / 5 + 1, if m < 10 { m + 3 } else { m - 9 });
    let year = era * 400 + year + u64::from(month <= 2);
    format!("{year:04}-{month:02}-{d:02}T{:02}:{:02}:{:02}Z", time / 3600, time / 60 % 60, time % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use op_core::{split, History, SplitBy, System};

    const NOW: u64 = 1_766_560_652_000;

    fn event(name: &str, players: &[&str]) -> Tournament {
        let mut t = Tournament::new(name, System::Swiss, 3);
        t.add_players(players.iter().map(|p| Player::named(p, None)).collect()).unwrap();
        t
    }

    /// Publishes and keeps the record, as the app does.
    fn publish(all: &mut [Tournament], index: usize, now: u64) -> Published {
        let ready = prepare(all, index, now).unwrap();
        if ready.record.is_some() {
            all[index].publication = ready.record;
        }
        all[index].publication.clone().unwrap()
    }

    fn change(history: &mut History, all: &mut Vec<Tournament>, apply: impl FnOnce(&mut Vec<Tournament>)) {
        let before = all.clone();
        apply(all);
        history.record(before, all);
    }

    fn id_of(p: &Published, name: &str) -> u32 {
        p.players.iter().find(|k| k.name == name).unwrap().id
    }

    #[test]
    fn a_new_event_of_the_same_name_never_takes_the_id_of_a_deleted_one() {
        let mut all = vec![event("Friday Blitz", &["A", "B"])];
        let first = publish(&mut all, 0, NOW);
        all.remove(0);
        all.push(event("Friday Blitz", &["A", "B"]));
        assert_ne!(publish(&mut all, 0, NOW).id, first.id);
    }

    #[test]
    fn deleting_one_leaves_the_others_their_ids_when_they_move_up() {
        let mut all = vec![event("One", &["A"]), event("Two", &["B"])];
        let (one, two) = (publish(&mut all, 0, NOW), publish(&mut all, 1, NOW));
        all.remove(0);
        let now = publish(&mut all, 0, NOW);
        assert_eq!(now, two);
        assert_ne!(now.id, one.id);
    }

    #[test]
    fn two_events_of_one_name_have_two_ids() {
        let mut all = vec![event("Open", &["A"]), event("Open", &["A"])];
        assert_ne!(publish(&mut all, 0, NOW).id, publish(&mut all, 1, NOW).id);
    }

    #[test]
    fn a_renamed_event_keeps_its_id_and_its_old_name_does_not_carry_it() {
        let (mut history, mut all) = (History::new(), vec![event("A", &["P"])]);
        let first = publish(&mut all, 0, NOW);
        change(&mut history, &mut all, |all| all[0].rename("B").unwrap());
        assert_eq!(publish(&mut all, 0, NOW + 1).id, first.id);
        assert!(history.undo(&mut all));
        assert_eq!(all[0].name, "A");
        assert_eq!(publish(&mut all, 0, NOW + 2).id, first.id);
        change(&mut history, &mut all, |all| all.push(event("B", &["P"])));
        assert_ne!(publish(&mut all, 1, NOW + 3).id, first.id);
    }

    #[test]
    fn every_group_of_a_split_event_is_a_new_event() {
        let (mut history, mut all) = (History::new(), vec![event("Open", &["A", "B", "C", "D"])]);
        let whole = publish(&mut all, 0, NOW);
        change(&mut history, &mut all, |all| split(all, 0, SplitBy::Rating, 2).unwrap());
        let (a, b) = (publish(&mut all, 0, NOW), publish(&mut all, 1, NOW));
        assert!(a.id != whole.id && b.id != whole.id && a.id != b.id);
        assert!(history.undo(&mut all));
        assert_eq!(publish(&mut all, 0, NOW).id, whole.id);
    }

    #[test]
    fn undo_never_takes_the_revision_or_a_player_id_back() {
        let (mut history, mut all) = (History::new(), vec![event("Open", &["A", "B"])]);
        change(&mut history, &mut all, |all| all[0].add_text("C").unwrap());
        let first = publish(&mut all, 0, NOW);
        assert!(history.undo(&mut all));
        // The clock has been set back as well.
        let second = publish(&mut all, 0, NOW - 5000);
        assert_eq!(second.id, first.id);
        assert!(second.revision > first.revision);
        change(&mut history, &mut all, |all| all[0].add_text("D").unwrap());
        assert!(id_of(&publish(&mut all, 0, NOW), "D") > id_of(&first, "C"));
    }

    #[test]
    fn undo_of_another_event_being_added_keeps_what_was_published_since() {
        let (mut history, mut all) = (History::new(), vec![event("Open", &["A"])]);
        change(&mut history, &mut all, |all| all.push(event("Second", &["B"])));
        let first = publish(&mut all, 0, NOW);
        assert!(history.undo(&mut all));
        assert_eq!(publish(&mut all, 0, NOW), first);
        // Undone and made anew: another event.
        assert!(history.redo(&mut all));
        let second = publish(&mut all, 1, NOW);
        assert!(history.undo(&mut all));
        change(&mut history, &mut all, |all| all.push(event("Second", &["B"])));
        assert_ne!(publish(&mut all, 1, NOW).id, second.id);
    }

    #[test]
    fn a_file_opened_twice_does_not_take_over_the_event() {
        let mut all = vec![event("Open", &["A"])];
        let first = publish(&mut all, 0, NOW);
        let copy = Tournament::from_json(&serde_json::to_string(&all[0]).unwrap()).unwrap();
        // On another computer it is the same event.
        assert_eq!(publish(&mut [copy.clone()], 0, NOW), first);
        all.push(copy);
        assert_ne!(publish(&mut all, 1, NOW).id, first.id);
        assert_eq!(publish(&mut all, 0, NOW), first);
    }

    #[test]
    fn the_revision_moves_only_when_something_published_changed() {
        let mut all = vec![event("Open", &["A", "B"])];
        let first = publish(&mut all, 0, NOW);
        assert_eq!((first.revision, first.updated_at.as_str()), (NOW, "2025-12-24T07:17:32Z"));
        assert!(prepare(&all, 0, NOW + 9000).unwrap().record.is_none());
        // Not published, so not news either.
        all[0].players[0].contact = "13800000000".into();
        assert_eq!(publish(&mut all, 0, NOW + 9000).revision, first.revision);
        all[0].pair_next_round().unwrap();
        assert_eq!(publish(&mut all, 0, NOW + 9000).revision, NOW + 9000);
    }

    #[test]
    fn players_keep_their_ids_when_the_list_changes() {
        let mut all = vec![event("Open", &["Bo", "Li Wei", "Li Wei"])];
        all[0].players[1].birth = "2015".into();
        all[0].players[2].birth = "2016".into();
        let first = publish(&mut all, 0, NOW);
        let of = |p: &Published, birth: &str| p.players.iter().find(|k| k.birth == birth).unwrap().id;
        assert_ne!(of(&first, "2015"), of(&first, "2016"));
        // Someone stronger moves everyone down.
        all[0].add_players(vec![Player::named("Top", Some(2000))]).unwrap();
        let second = publish(&mut all, 0, NOW);
        assert_eq!(second.players[0].name, "Top");
        assert_eq!((id_of(&second, "Bo"), of(&second, "2015"), of(&second, "2016")), (id_of(&first, "Bo"), of(&first, "2015"), of(&first, "2016")));
        // A name put right after the start is the same person; one who left
        // leaves an id nobody else gets.
        let bo = second.players.iter().position(|k| k.name == "Bo").unwrap();
        all[0].remove_player(1).unwrap();
        publish(&mut all, 0, NOW);
        all[0].pair_next_round().unwrap();
        publish(&mut all, 0, NOW);
        all[0].players[bo - 1].name = "Bob".into();
        let third = publish(&mut all, 0, NOW);
        assert_eq!(id_of(&third, "Bob"), id_of(&first, "Bo"));
        all[0].add_text("Late").unwrap();
        assert!(id_of(&publish(&mut all, 0, NOW), "Late") > id_of(&second, "Top"));
    }

    #[test]
    fn what_is_kept_for_finding_people_again_is_not_published() {
        let mut all = vec![event("Open", &["A"])];
        all[0].players[0].birth = "2015-03-04".into();
        all[0].players[0].club = "Secret Club".into();
        publish(&mut all, 0, NOW);
        let sealed = String::from_utf8(prepare(&all, 0, NOW).unwrap().event.json()).unwrap();
        for text in [sealed, all[0].published().to_string(), serde_json::to_string(&op_core::views(&all)).unwrap().replace(r#""birth":"2015-03-04""#, "").replace(r#""club":"Secret Club""#, "")] {
            assert!(!text.contains("2015-03-04") && !text.contains("Secret") && !text.contains("digest"));
        }
    }

    #[test]
    fn times_are_written_in_utc() {
        assert_eq!(utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(utc(951_782_399_000), "2000-02-28T23:59:59Z");
        assert_eq!(utc(951_782_400_000), "2000-02-29T00:00:00Z");
        assert_eq!(utc(4_107_542_400_000), "2100-03-01T00:00:00Z");
    }

    fn secret(t: &mut Tournament, place: usize) {
        t.publication = hide(t, place, true).unwrap();
    }

    fn rated(name: &str, rating: u32) -> Player {
        let mut p = Player::named(name, None);
        p.rating = Some(rating.try_into().unwrap());
        p
    }

    /// What phones get, which must not say who the hidden one is.
    fn sent(all: &mut [Tournament], now: u64) -> String {
        let ready = prepare(all, 0, now).unwrap();
        if ready.record.is_some() {
            all[0].publication = ready.record;
        }
        String::from_utf8(ready.event.json()).unwrap()
    }

    #[test]
    fn a_hidden_player_is_nowhere_in_the_data_but_plays_and_scores() {
        let mut all = vec![event("Junior", &["Adam", "Bella", "Carl", "Dora"])];
        let mut child = Player::named("Zoe Secretname", None);
        child.fide_id = Some(987_654_321);
        child.latin_name = "Zed Hiddenlatin".to_owned();
        child.title = "WCM".to_owned();
        child.federation = "XQZ".to_owned();
        all[0].add_players(vec![child]).unwrap();
        all[0].pair_next_round().unwrap();
        for board in 0..all[0].rounds[0].boards.len() {
            all[0].set_result(0, board, Some(op_core::GameResult::Draw)).unwrap();
        }
        let open = sent(&mut all, NOW);
        let place = all[0].players.iter().position(|p| p.name == "Zoe Secretname").unwrap();
        secret(&mut all[0], place);
        let closed = sent(&mut all, NOW + 1);
        for leak in ["Secretname", "Zoe", "987654321", "Hiddenlatin", "WCM", "XQZ"] {
            assert!(open.contains(leak), "{leak}");
            assert!(!closed.contains(leak), "{leak} leaked");
        }
        let read = |s: &str| {
            let e: serde_json::Value = serde_json::from_str(s).unwrap();
            let part = |key: &str| e.get(key).or_else(|| e["details"].get(key)).unwrap().clone();
            (part("revision").as_u64().unwrap(), part("rounds"), part("standings"))
        };
        let (before, after) = (read(&open), read(&closed));
        let event = prepare(&all, 0, NOW + 1).unwrap().event;
        let entry = serde_json::to_string(&crate::list::Entry::new(&event).unwrap()).unwrap();
        assert!(!entry.contains("987654321"), "{entry}");
        assert!(after.0 > before.0);
        assert_eq!((after.1, after.2), (before.1, before.2));
    }

    #[test]
    fn a_corrected_name_stays_hidden_when_the_list_is_in_another_order() {
        let mut all = vec![event("Junior", &[])];
        all[0].add_players(vec![rated("Misspelt", 1500), rated("Other", 1400)]).unwrap();
        secret(&mut all[0], 0);
        sent(&mut all, NOW);
        all[0].players.swap(0, 1);
        all[0].players[1].name = "Corrected".to_owned();
        let json = sent(&mut all, NOW + 1);
        assert!(!json.contains("Corrected") && !json.contains("Misspelt"), "{json}");
        assert!(json.contains("Other"));
        assert_eq!(hidden(&all[0]), [false, true]);
    }

    #[test]
    fn a_newcomer_in_the_place_of_a_renamed_one_does_not_give_them_away() {
        let mut all = vec![event("Junior", &["Old", "Other"])];
        secret(&mut all[0], 0);
        sent(&mut all, NOW);
        all[0].players[0].name = "Newcomer".to_owned();
        all[0].add_players(vec![Player::named("Renamed", None)]).unwrap();
        let json = sent(&mut all, NOW + 1);
        assert!(!json.contains("Renamed") && !json.contains("Newcomer"), "{json}");
    }

    #[test]
    fn a_hidden_player_who_is_removed_and_comes_back_is_still_hidden() {
        let mut all = vec![event("Junior", &["Kid", "Other"])];
        secret(&mut all[0], 0);
        sent(&mut all, NOW);
        all[0].remove_player(1).unwrap();
        sent(&mut all, NOW + 1);
        sent(&mut all, NOW + 2);
        all[0].add_players(vec![Player::named("Kid", None)]).unwrap();
        assert!(!sent(&mut all, NOW + 3).contains("Kid"));
        let who: Vec<bool> = all[0].players.iter().map(|p| p.name == "Kid").collect();
        assert_eq!(hidden(&all[0]), who);
    }

    #[test]
    fn hiding_outlasts_undo_and_a_copy_and_can_be_taken_back() {
        let (mut history, mut all) = (History::new(), vec![event("Junior", &["Kid", "Other"])]);
        change(&mut history, &mut all, |all| all[0].rename("Juniors").unwrap());
        secret(&mut all[0], 0);
        assert!(!sent(&mut all, NOW).contains("Kid"));
        assert!(history.undo(&mut all));
        assert!(!sent(&mut all, NOW + 1).contains("Kid"));
        assert!(history.redo(&mut all));
        assert!(!sent(&mut all, NOW + 2).contains("Kid"));

        // The same file opened twice gets another id and hides the same people.
        let mut copy = vec![all[0].clone(), all[0].clone()];
        let ready = prepare(&copy, 1, NOW + 3).unwrap();
        assert!(!String::from_utf8(ready.event.json()).unwrap().contains("Kid"));
        copy[1].publication = ready.record;
        assert_eq!(hidden(&copy[1]), [true, false]);

        let before = all[0].publication.as_ref().unwrap().revision;
        all[0].publication = hide(&all[0], 0, false).unwrap();
        assert!(sent(&mut all, NOW + 4).contains("Kid"));
        assert!(all[0].publication.as_ref().unwrap().revision > before);
    }

    #[test]
    fn hiding_does_not_put_a_withdrawn_event_back() {
        let mut all = vec![event("Junior", &["Kid", "Other"])];
        sent(&mut all, NOW);
        all[0].publication = Some(withdraw(&all[0], NOW + 1).unwrap().1);
        secret(&mut all[0], 0);
        assert!(all[0].publication.as_ref().unwrap().withdrawn);
        let json = sent(&mut all, NOW + 2);
        assert!(!json.contains("Kid") && !json.contains("Other"));
    }

    #[test]
    fn a_thousand_players_are_listed_at_once() {
        let names: Vec<String> = (0..1000).map(|i| format!("Player {i}")).collect();
        let mut all = vec![event("Big", &names.iter().map(String::as_str).collect::<Vec<_>>())];
        secret(&mut all[0], 999);
        let start = std::time::Instant::now();
        assert_eq!(hidden(&all[0]).iter().filter(|h| **h).count(), 1);
        assert!(start.elapsed().as_secs() < 2, "{:?}", start.elapsed());
    }

    #[test]
    fn the_local_results_page_hides_the_same_players_and_changes_nothing_else() {
        let mut t = event("Junior", &["Other"]);
        let mut child = rated("Zoe Secretname", 1234);
        child.fide_id = Some(987_654_321);
        child.title = "WCM".to_owned();
        child.federation = "XQZ".to_owned();
        t.add_players(vec![child]).unwrap();
        t.pair_next_round().unwrap();
        assert_eq!(shared(&t), t.published());
        let place = t.players.iter().position(|p| p.name == "Zoe Secretname").unwrap();
        secret(&mut t, place);
        let (open, closed) = (t.published(), shared(&t));
        let text = closed.to_string();
        for leak in ["Secretname", "987654321", "1234", "WCM", "XQZ"] {
            assert!(open.to_string().contains(leak), "{leak}");
            assert!(!text.contains(leak), "{leak} leaked");
        }
        assert_eq!(closed["players"][1 - place], open["players"][1 - place]);
        for key in ["rounds", "standings", "name", "info"] {
            assert_eq!(closed[key], open[key], "{key}");
        }
        assert_eq!(closed["players"][place].as_object().unwrap().keys().collect::<Vec<_>>(), open["players"][place].as_object().unwrap().keys().collect::<Vec<_>>());
    }
}

use super::*;

fn guest(hub: &Hub, n: u8) -> Session {
    Session::join_on(Box::new(hub.endpoint(addr(n))), Box::new(secret()), &[addr(1)], 0, "Guest", u64::from(n))
}

fn voice(events: &[Event]) -> bool {
    events.iter().any(|e| matches!(e, Event::Voice(_)))
}

#[test]
fn mixed_builds_share_state_and_only_send_negotiated_voice() {
    for (host_voice, guest_voice) in [(true, true), (false, true), (true, false)] {
        let hub = Hub::new();
        let mut host = Session::host_on(Box::new(hub.endpoint(addr(1))), Box::new(secret()));
        let mut guest = guest(&hub, 2);
        if !host_voice {
            host.offer.without_voice();
        }
        if !guest_voice {
            guest.offer.without_voice();
        }
        host.set_state(state(1.0));
        guest.set_state(state(2.0));
        let mut clock = Instant::now();
        let has_state = |events: &[Event]| events.iter().any(|e| matches!(e, Event::State { .. }));
        run(&mut [&mut host, &mut guest], &mut clock, Duration::from_millis(10), |seen| has_state(&seen[0]) && has_state(&seen[1]));
        let both = host_voice && guest_voice;
        assert_eq!(host.supports(addr(2), features::VOICE), both);
        assert_eq!(guest.supports(addr(1), features::VOICE), both);
        let before = (host.sent.borrow().clone(), guest.sent.borrow().clone());
        host.send_voice(vec![1]);
        guest.send_voice(vec![2]);
        if !both {
            assert_eq!(*host.sent.borrow(), before.0);
            assert_eq!(*guest.sent.borrow(), before.1);
        }
        host.tick(clock);
        guest.tick(clock);
        assert_eq!(voice(&host.take_events()), both);
        assert_eq!(voice(&guest.take_events()), both);
    }
}

#[test]
fn incompatible_rules_and_cores_never_allocate_a_slot() {
    for (side, reason) in [(0, Mismatch::Required(100001)), (1, Mismatch::Required(100001)), (1, Mismatch::Core)] {
        let hub = Hub::new();
        let mut host = Session::host_on(Box::new(hub.endpoint(addr(1))), Box::new(secret()));
        let mut guest = guest(&hub, 2);
        let offer = if side == 0 { &mut host.offer } else { &mut guest.offer };
        match reason {
            Mismatch::Required(id) => offer.require(id),
            Mismatch::Core => offer.other_core(),
        }
        let now = Instant::now();
        guest.tick(now);
        host.tick(now);
        guest.tick(now);
        assert_eq!(guest.take_events(), [Event::Incompatible(reason)]);
        assert_eq!(guest.id(), None);
        assert!(host.peers.is_empty() && host.take_events().is_empty());
    }
}

#[test]
fn late_join_cannot_downgrade_an_active_lobby() {
    let hub = Hub::new();
    let mut host = Session::host_on(Box::new(hub.endpoint(addr(1))), Box::new(secret()));
    let mut first = guest(&hub, 2);
    let mut late = guest(&hub, 3);
    host.offer.require(100001);
    first.offer.require(100001);
    let now = Instant::now();
    first.tick(now);
    host.tick(now);
    first.tick(now);
    assert_eq!(first.id(), Some(1));
    late.tick(now);
    host.tick(now);
    late.tick(now);
    assert_eq!(late.take_events(), [Event::Incompatible(Mismatch::Required(100001))]);
    assert_eq!(host.peers.len(), 1);
    let mut compatible = guest(&hub, 4);
    compatible.offer.require(100001);
    compatible.offer.without_voice();
    compatible.tick(now);
    host.tick(now);
    compatible.tick(now);
    assert_eq!(compatible.id(), Some(2));
    host.send_voice(vec![1]);
    first.tick(now);
    compatible.tick(now);
    assert!(voice(&first.take_events()));
    assert!(!voice(&compatible.take_events()));
}

#[test]
fn unknown_extensions_are_skipped_but_bad_lengths_count() {
    let (_, mut host, _, now) = host_with_raw_guest();
    let bad = host.bad_messages(1);
    let mut packet = encode(&Msg::Voice(VoiceFrame { player: 1, seq: 1, data: vec![1] }));
    packet[6..10].copy_from_slice(&u32::MAX.to_le_bytes());
    host.handle(&packet, addr(2), now);
    assert_eq!(host.bad_messages(1), bad);
    assert!(host.take_events().is_empty());
    host.handle(&packet[..packet.len() - 1], addr(2), now);
    packet.push(0);
    host.handle(&packet, addr(2), now);
    packet.resize(12 + 1025, 0);
    packet[10..12].copy_from_slice(&1025u16.to_le_bytes());
    host.handle(&packet, addr(2), now);
    assert_eq!(host.bad_messages(1), bad + 3);
}

#[test]
fn a_selection_outside_the_offer_never_opens_gameplay() {
    let hub = Hub::new();
    let mut guest = guest(&hub, 2);
    guest.offer.without_voice();
    let now = Instant::now();
    let proof = secret().answer(2, Some(1));
    guest.handle(&encode(&Msg::Welcome { id: 1, proof, agreed: Offer::default() }), addr(1), now);
    guest.handle(&encode(&Msg::State { id: 0, seq: 1, state: state(1.0) }), addr(1), now);
    assert_eq!(guest.host_addr(), None);
    assert_eq!(guest.id(), None);
    assert!(guest.take_events().is_empty());
}

#[test]
fn moving_host_retries_a_lost_selection_before_resuming() {
    let (hub, _old, mut guest, now) = host_with_raw_guest();
    let mut moved = Session::host_on(Box::new(hub.endpoint(addr(3))), Box::new(secret()));
    moved.offer.without_voice();
    assert!(guest.move_host(addr(3)));
    guest.tick(now);
    moved.tick(now);
    let mut buf = [0; 1500];
    while guest.transport.recv_from(&mut buf).unwrap().is_some() {}
    assert!(guest.host_agreement.is_none());
    let later = now + HELLO_EVERY;
    guest.tick(later);
    moved.tick(later);
    guest.tick(later);
    assert!(guest.host_agreement.is_some());
    assert!(!guest.supports(addr(3), features::VOICE));
}

#[test]
fn renegotiation_pauses_senders_and_refusal_retires_peers() {
    let (hub, mut host, mut guest, now) = host_with_raw_guest();
    host.set_state(state(2.0));
    let mut clock = now;
    run(&mut [&mut host, &mut guest], &mut clock, Duration::from_millis(10), |seen| seen[1].iter().any(|e| matches!(e, Event::State { id: 0, .. })));
    guest.send_hit(hit(1));
    assert!(!guest.world.hit_copies.is_empty());
    guest.handle(&encode(&Msg::Who), addr(1), clock);
    guest.send_hit(hit(2));
    assert!(guest.world.hit_copies.is_empty());
    assert!(!guest.send_voice(vec![1]));
    let seq = guest.seq;
    assert!(guest.send_reliable(None, vec![1]));
    let resent = guest.rel.resent;
    guest.tick(clock);
    guest.tick(clock + Duration::from_secs(2));
    assert_eq!(guest.seq, seq);
    assert_eq!(guest.rel.resent, resent);
    assert!(guest.move_host(addr(3)));
    let mut replacement = Session::host_on(Box::new(hub.endpoint(addr(3))), Box::new(secret()));
    replacement.offer.other_core();
    let later = clock + Duration::from_secs(3);
    guest.tick(later);
    replacement.tick(later);
    guest.tick(later);
    let events = guest.take_events();
    assert!(events.contains(&Event::Left(0)));
    assert!(events.contains(&Event::Incompatible(Mismatch::Core)));
    assert!(guest.peers.is_empty());
    assert_eq!(guest.id(), None);
}

/// A host's restart for a load goes only to a guest that agreed to it (#5908): one without
/// the feature hears nothing, and finds the host lost as before.
#[test]
fn a_restart_is_told_only_to_a_guest_with_the_feature() {
    for guest_has in [true, false] {
        let hub = Hub::new();
        let mut host = Session::host_on(Box::new(hub.endpoint(addr(1))), Box::new(secret()));
        let mut guest = guest(&hub, 2);
        if !guest_has {
            guest.offer.without(features::RESTART);
        }
        host.set_state(state(1.0));
        guest.set_state(state(2.0));
        let mut clock = Instant::now();
        let has_state = |events: &[Event]| events.iter().any(|e| matches!(e, Event::State { .. }));
        run(&mut [&mut host, &mut guest], &mut clock, Duration::from_millis(10), |seen| has_state(&seen[0]) && has_state(&seen[1]));
        assert_eq!(host.supports(addr(2), features::RESTART), guest_has);
        let before = host.sent.borrow().clone();
        host.restarting();
        if !guest_has {
            assert_eq!(*host.sent.borrow(), before, "nothing sent to a guest without the feature");
        }
        guest.tick(clock);
        assert_eq!(guest.take_events().contains(&Event::HostRestarting), guest_has);
    }
}

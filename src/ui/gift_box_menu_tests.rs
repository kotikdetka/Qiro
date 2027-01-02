use super::{Act, Facts, PinGate, ResaleGate, TransferGate, entries};

fn someone_elses() -> Facts {
    Facts {
        unique: true,
        tile: false,
        pin: None,
        shown: None,
        resale: ResaleGate::Unavailable,
        listed: false,
        offer: false,
        craft: false,
        transfer: TransferGate::Unavailable,
        worn: None,
        delete: false,
    }
}

fn own() -> Facts {
    Facts {
        pin: Some(PinGate::Pin),
        shown: Some(true),
        resale: ResaleGate::Ready,
        craft: true,
        transfer: TransferGate::Ready { star_count: 25 },
        worn: Some(false),
        ..someone_elses()
    }
}

#[test]
fn others_gift_has_its_link_only_and_an_offer_when_taken() {
    assert_eq!(entries(&someone_elses()), [Act::CopyLink, Act::Share]);
    let facts = Facts {
        offer: true,
        ..someone_elses()
    };
    assert_eq!(entries(&facts), [Act::CopyLink, Act::Share, Act::Offer]);
}

#[test]
fn own_gift_keeps_the_order_of_telegram() {
    let link = [Act::Pin, Act::CopyLink, Act::Share];
    let in_box = [Act::Craft, Act::Transfer, Act::Wear(true), Act::Sell];
    assert_eq!(entries(&own()), [link.as_slice(), &in_box].concat());
    let tile = Facts {
        tile: true,
        listed: true,
        ..own()
    };
    let on_tile = [
        Act::Show(false),
        Act::ChangePrice,
        Act::Unlist,
        Act::Craft,
        Act::Transfer,
        Act::Wear(true),
    ];
    assert_eq!(entries(&tile), [link.as_slice(), &on_tile].concat());
}

#[test]
fn a_plain_gift_offers_only_what_it_can() {
    let plain = Facts {
        unique: false,
        pin: Some(PinGate::Unavailable),
        ..someone_elses()
    };
    assert!(entries(&plain).is_empty());
    let deletable = Facts {
        delete: true,
        ..plain
    };
    assert_eq!(entries(&deletable), [Act::Delete]);
}

#[test]
fn a_locked_gift_says_when() {
    let locked = Facts {
        resale: ResaleGate::Later(9),
        transfer: TransferGate::Later(7),
        craft: false,
        ..own()
    };
    let acts = entries(&locked);
    assert!(acts.contains(&Act::SellLater(9)) && acts.contains(&Act::TransferLater(7)));
    assert!(!acts.contains(&Act::Sell) && !acts.contains(&Act::Transfer));
}

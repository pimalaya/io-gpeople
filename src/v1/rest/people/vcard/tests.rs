//! Tests of the vCard bridge: the projection of a person onto a vCard and
//! back, its stash and its merge onto the server copy.

use alloc::{
    format,
    string::{String, ToString},
    vec,
    vec::Vec,
};

use crate::v1::rest::people::{
    GpeopleAddress, GpeopleBiography, GpeopleBirthday, GpeopleClientData,
    GpeopleContactGroupMembership, GpeopleContentType, GpeopleDate, GpeopleEmailAddress,
    GpeopleExternalId, GpeopleFieldMetadata, GpeopleImClient, GpeopleMembership,
    GpeopleMiscKeyword, GpeopleMiscKeywordType, GpeopleName, GpeopleNickname, GpeopleNicknameType,
    GpeopleOccupation, GpeopleOrganization, GpeoplePerson, GpeoplePersonField, GpeoplePhoneNumber,
    GpeopleRelation, GpeopleSource, GpeopleSourceType, GpeopleUrl,
    vcard::{GPEOPLE_PERSON_STASH_KEY, stash_lines},
};

/// A person holding only the stash `value`, as People hands it back.
fn stashed(value: String) -> GpeoplePerson {
    GpeoplePerson {
        client_data: vec![GpeopleClientData {
            key: Some(GPEOPLE_PERSON_STASH_KEY.into()),
            value: Some(value),
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[test]
fn a_stash_stored_with_its_folds_reads_back_whole() {
    let long = format!("X-CUSTOM-FIELD:{}", "abcdefghij".repeat(15));
    let stored = format!(
        "{}\r\n {}\r\n\t{}\nGENDER:F",
        &long[..75],
        &long[75..149],
        &long[149..],
    );

    let person = stashed(stored);
    assert_eq!(stash_lines(&person), [long.as_str(), "GENDER:F"]);

    let restored = person.to_vcard().replace("\r\n ", "");
    assert!(restored.contains(&format!("\r\n{long}\r\nGENDER:F\r\n")));
}

#[test]
fn a_stored_blank_line_ends_the_line_before_it() {
    let person = stashed("GENDER:F\n\r\n X-FOO:a\n\n\tX-BAR:b".into());
    assert_eq!(stash_lines(&person), ["GENDER:F", "X-FOO:a", "X-BAR:b"]);
}

/// A xorshift generator: random cases, the same on every run.
struct Cases(u64);

impl Cases {
    fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % bound as u64) as usize
    }

    fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len())]
    }

    /// An unmanaged logical line: any name, parameters and value.
    fn line(&mut self) -> String {
        const NAMES: &[&str] = &[
            "UID",
            "GENDER",
            "CATEGORIES",
            "KEY",
            "PHOTO",
            "GEO",
            "x-lower",
            "item1.X-ABLABEL",
        ];
        const PARAMS: &[&str] = &[
            "",
            ";TYPE=a,b",
            ";VALUE=uri",
            ";LANGUAGE=fr;PREF=1",
            ";X-P=\"quoted; with: marks\"",
            ";X-P=é日",
        ];
        const NAME_CHARS: &[char] = &['A', 'z', '0', '9', '-'];
        const VALUE_CHARS: &[char] = &[
            'a', 'Z', '0', ' ', '\t', ';', ',', ':', '\\', '"', '=', '-', 'é', 'ß', '日', '本',
            '😀',
        ];

        let mut line = match self.below(2) {
            0 => self.pick(NAMES).to_string(),
            _ => {
                let len = 1 + self.below(40);
                let name = (0..len).map(|_| self.pick(NAME_CHARS));
                format!("X-{}", name.collect::<String>())
            }
        };

        line.push_str(self.pick(PARAMS));
        line.push(':');

        let len = self.pick(&[0, 1, 8, 60, 75, 150, 400]);
        let len = self.below(len + 1);
        line.extend((0..len).map(|_| self.pick(VALUE_CHARS)));

        line
    }

    /// `line` as it travels: folded at any char, any number of times.
    fn fold(&mut self, line: &str, eol: &str) -> String {
        let every = self.pick(&[1, 3, 20, 75, 1000]);
        let mut folded = String::new();

        for (i, c) in line.chars().enumerate() {
            if i > 0 && self.below(every) == 0 {
                folded.push_str(eol);
                folded.push(self.pick(&[' ', '\t']));
            }
            folded.push(c);
        }

        folded
    }
}

#[test]
fn stash_round_trips_any_property() {
    let mut cases = Cases(0x9E37_79B9_7F4A_7C15);

    for case in 0..2000 {
        let eol = cases.pick(&["\r\n", "\n"]);
        let lines: Vec<String> = (0..1 + cases.below(4)).map(|_| cases.line()).collect();
        let folded: Vec<String> = lines.iter().map(|line| cases.fold(line, eol)).collect();
        let vcard = format!(
            "BEGIN:VCARD{eol}VERSION:4.0{eol}FN:X{eol}{}{eol}END:VCARD{eol}",
            folded.join(eol),
        );

        let person = GpeoplePerson::from_vcard(&vcard).unwrap().person;
        assert_eq!(stash_lines(&person), lines, "case {case}: {vcard:?}");

        let restored = person.to_vcard();
        let unfolded = restored.replace("\r\n ", "");
        for line in &lines {
            let line = format!("\r\n{line}\r\n");
            assert!(unfolded.contains(&line), "case {case}: {restored:?}");
        }

        let back = GpeoplePerson::from_vcard(&restored).unwrap().person;
        assert_eq!(back, person, "case {case}: {restored:?}");

        // NOTE: the shape stored before the stash held logical lines.
        let stored: Vec<&str> = folded.iter().map(|line| line.trim_end()).collect();
        let legacy = stashed(stored.join("\n"));
        let trimmed: Vec<&str> = lines.iter().map(|line| line.trim_end()).collect();
        assert_eq!(stash_lines(&legacy), trimmed, "case {case}: {stored:?}");
    }
}

#[test]
fn from_vcard_names_the_properties_it_drops() {
    let blob = "A".repeat(10_000);
    let vcard = format!(
        "BEGIN:VCARD\r\nVERSION:4.0\r\nFN:X\r\nPHOTO;MEDIATYPE=image/jpeg:data:{blob}\r\n\
         item1.key:data:{blob}\r\nX-FOO:bar\r\nEND:VCARD\r\n"
    );

    let projected = GpeoplePerson::from_vcard(&vcard).unwrap();
    assert_eq!(projected.dropped, ["PHOTO", "ITEM1.KEY"]);
    assert_eq!(stash_lines(&projected.person), ["X-FOO:bar"]);

    let small = "BEGIN:VCARD\r\nVERSION:4.0\r\nFN:X\r\nX-FOO:bar\r\nEND:VCARD\r\n";
    assert_eq!(GpeoplePerson::from_vcard(small).unwrap().dropped, [""; 0]);
}

/// Every field the projection manages, the widest update mask.
const MANAGED: &[GpeoplePersonField] = &[
    GpeoplePersonField::Addresses,
    GpeoplePersonField::Biographies,
    GpeoplePersonField::Birthdays,
    GpeoplePersonField::ClientData,
    GpeoplePersonField::EmailAddresses,
    GpeoplePersonField::ImClients,
    GpeoplePersonField::Names,
    GpeoplePersonField::Nicknames,
    GpeoplePersonField::Occupations,
    GpeoplePersonField::Organizations,
    GpeoplePersonField::PhoneNumbers,
    GpeoplePersonField::Relations,
    GpeoplePersonField::Urls,
];

/// A person filling every field the projection manages.
fn full_person() -> GpeoplePerson {
    GpeoplePerson {
        names: vec![GpeopleName {
            unstructured_name: Some("Jane Doe".into()),
            family_name: Some("Doe".into()),
            given_name: Some("Jane".into()),
            middle_name: Some("Q.".into()),
            honorific_prefix: Some("Dr.".into()),
            honorific_suffix: Some("PhD".into()),
            ..Default::default()
        }],
        nicknames: vec![GpeopleNickname {
            value: Some("Janie".into()),
            ..Default::default()
        }],
        email_addresses: vec![GpeopleEmailAddress {
            value: Some("jane@doe.org".into()),
            email_type: Some("home".into()),
            ..Default::default()
        }],
        im_clients: vec![GpeopleImClient {
            username: Some("jane@doe.org".into()),
            protocol: Some("xmpp".into()),
            ..Default::default()
        }],
        phone_numbers: vec![
            GpeoplePhoneNumber {
                value: Some("+331111".into()),
                phone_type: Some("work".into()),
                ..Default::default()
            },
            GpeoplePhoneNumber {
                value: Some("+333333".into()),
                phone_type: Some("mobile".into()),
                ..Default::default()
            },
        ],
        addresses: vec![GpeopleAddress {
            street_address: Some("12 Main St".into()),
            city: Some("Paris".into()),
            region: Some("IDF".into()),
            postal_code: Some("75000".into()),
            country: Some("France".into()),
            address_type: Some("home".into()),
            ..Default::default()
        }],
        organizations: vec![GpeopleOrganization {
            name: Some("ACME".into()),
            department: Some("R&D".into()),
            title: Some("Boss".into()),
            ..Default::default()
        }],
        occupations: vec![GpeopleOccupation {
            value: Some("Engineer".into()),
            ..Default::default()
        }],
        urls: vec![GpeopleUrl {
            value: Some("https://doe.org".into()),
            ..Default::default()
        }],
        birthdays: vec![GpeopleBirthday {
            date: Some(GpeopleDate {
                year: Some(1983),
                month: Some(4),
                day: Some(1),
            }),
            ..Default::default()
        }],
        biographies: vec![GpeopleBiography {
            value: Some("a note".into()),
            content_type: Some(GpeopleContentType::TextPlain),
            ..Default::default()
        }],
        relations: vec![
            GpeopleRelation {
                person: Some("John Doe".into()),
                relation_type: Some("spouse".into()),
                ..Default::default()
            },
            GpeopleRelation {
                person: Some("Jimmy".into()),
                relation_type: Some("child".into()),
                ..Default::default()
            },
        ],
        ..Default::default()
    }
}

#[test]
fn to_vcard_projects_every_mapped_field() {
    let mut person = full_person();
    person.resource_name = "people/c123".into();

    let vcard = person.to_vcard();
    assert!(vcard.contains("VERSION:4.0\r\n"));
    assert!(vcard.contains("UID:c123\r\n"));
    assert!(vcard.contains("FN:Jane Doe\r\n"));
    assert!(vcard.contains("N:Doe;Jane;Q.;Dr.;PhD\r\n"));
    assert!(vcard.contains("NICKNAME:Janie\r\n"));
    assert!(vcard.contains("EMAIL;TYPE=home:jane@doe.org\r\n"));
    assert!(vcard.contains("IMPP:xmpp:jane@doe.org\r\n"));
    assert!(vcard.contains("TEL;TYPE=work:+331111\r\n"));
    assert!(vcard.contains("TEL;TYPE=cell:+333333\r\n"));
    assert!(vcard.contains("ADR;TYPE=home:;;12 Main St;Paris;IDF;75000;France\r\n"));
    assert!(vcard.contains("ORG:ACME;R&D\r\n"));
    assert!(vcard.contains("TITLE:Boss\r\n"));
    assert!(vcard.contains("ROLE:Engineer\r\n"));
    assert!(vcard.contains("URL:https://doe.org\r\n"));
    assert!(vcard.contains("BDAY:1983-04-01\r\n"));
    assert!(vcard.contains("NOTE:a note\r\n"));
    assert!(vcard.contains("RELATED;TYPE=spouse;VALUE=text:John Doe\r\n"));
    assert!(vcard.contains("RELATED;TYPE=child;VALUE=text:Jimmy\r\n"));
}

#[test]
fn from_vcard_reads_managed_props() {
    let vcard = "BEGIN:VCARD\r\nVERSION:4.0\r\nUID:abc\r\nFN:Jane Doe\r\n\
        N:Doe;Jane;Q.;Dr.;PhD\r\nNICKNAME:Janie,JJ\r\n\
        EMAIL;TYPE=home:jane@doe.org\r\nIMPP:xmpp:jane@doe.org\r\n\
        TEL;TYPE=cell:+333333\r\nTEL;TYPE=home,voice:+332222\r\nTEL:+331111\r\n\
        ADR;TYPE=home:box;ext;12 Main St;Paris;IDF;75000;France\r\nORG:ACME;R&D\r\n\
        TITLE:Boss\r\nROLE:Engineer\r\nURL:https://doe.org\r\nBDAY:1983-04-01\r\n\
        NOTE:a note\r\nRELATED;TYPE=spouse;VALUE=text:John Doe\r\n\
        RELATED;TYPE=child;VALUE=text:Jimmy\r\nEND:VCARD\r\n";

    let person = GpeoplePerson::from_vcard(vcard).unwrap().person;
    assert_eq!(person.resource_name, "");

    let name = &person.names[0];
    assert_eq!(name.unstructured_name.as_deref(), Some("Jane Doe"));
    assert_eq!(name.family_name.as_deref(), Some("Doe"));
    assert_eq!(name.given_name.as_deref(), Some("Jane"));
    assert_eq!(name.middle_name.as_deref(), Some("Q."));
    assert_eq!(name.honorific_prefix.as_deref(), Some("Dr."));
    assert_eq!(name.honorific_suffix.as_deref(), Some("PhD"));

    assert_eq!(person.nicknames.len(), 2);
    assert_eq!(person.nicknames[0].value.as_deref(), Some("Janie"));

    let email = &person.email_addresses[0];
    assert_eq!(email.value.as_deref(), Some("jane@doe.org"));
    assert_eq!(email.email_type.as_deref(), Some("home"));

    let im = &person.im_clients[0];
    assert_eq!(im.username.as_deref(), Some("jane@doe.org"));
    assert_eq!(im.protocol.as_deref(), Some("xmpp"));

    assert_eq!(person.phone_numbers.len(), 3);
    assert_eq!(
        person.phone_numbers[0].phone_type.as_deref(),
        Some("mobile")
    );
    assert_eq!(person.phone_numbers[1].phone_type.as_deref(), Some("home"));
    assert_eq!(person.phone_numbers[2].phone_type, None);

    let address = &person.addresses[0];
    assert_eq!(address.po_box.as_deref(), Some("box"));
    assert_eq!(address.extended_address.as_deref(), Some("ext"));
    assert_eq!(address.street_address.as_deref(), Some("12 Main St"));
    assert_eq!(address.city.as_deref(), Some("Paris"));
    assert_eq!(address.region.as_deref(), Some("IDF"));
    assert_eq!(address.postal_code.as_deref(), Some("75000"));
    assert_eq!(address.country.as_deref(), Some("France"));
    assert_eq!(address.address_type.as_deref(), Some("home"));

    let org = &person.organizations[0];
    assert_eq!(org.name.as_deref(), Some("ACME"));
    assert_eq!(org.department.as_deref(), Some("R&D"));
    assert_eq!(org.title.as_deref(), Some("Boss"));

    assert_eq!(person.occupations[0].value.as_deref(), Some("Engineer"));
    assert_eq!(person.urls[0].value.as_deref(), Some("https://doe.org"));

    let date = person.birthdays[0].date.as_ref().unwrap();
    assert_eq!(
        (date.year, date.month, date.day),
        (Some(1983), Some(4), Some(1))
    );

    assert_eq!(person.biographies[0].value.as_deref(), Some("a note"));

    assert_eq!(person.relations.len(), 2);
    assert_eq!(person.relations[0].person.as_deref(), Some("John Doe"));
    assert_eq!(person.relations[0].relation_type.as_deref(), Some("spouse"));
}

#[test]
fn changed_fields_shrinks_to_the_edit() {
    let base = "BEGIN:VCARD\r\nVERSION:4.0\r\nFN:Jane Doe\r\n\
        TEL;TYPE=cell:+333333\r\nEMAIL:jane@doe.org\r\n\
        NOTE:a note\r\nEND:VCARD\r\n";
    let edited = "BEGIN:VCARD\r\nVERSION:4.0\r\nFN:Jane Doe\r\n\
        TEL;TYPE=cell:+444444\r\nEMAIL:jane@doe.org\r\nEND:VCARD\r\n";

    let fields = GpeoplePerson::from_vcard(edited)
        .unwrap()
        .person
        .changed_fields(&GpeoplePerson::from_vcard(base).unwrap().person);
    assert_eq!(
        fields,
        vec![
            GpeoplePersonField::Biographies,
            GpeoplePersonField::PhoneNumbers
        ]
    );
}

#[test]
fn changed_fields_of_identical_cards_is_empty() {
    let vcard = full_person().to_vcard();
    let person = GpeoplePerson::from_vcard(&vcard).unwrap().person;
    assert!(person.changed_fields(&person.clone()).is_empty());
}

#[test]
fn round_trip() {
    let person = full_person();
    assert_eq!(
        GpeoplePerson::from_vcard(&person.to_vcard())
            .unwrap()
            .person,
        person
    );
}

#[test]
fn stash_preserves_unprojected_props() {
    let vcard = "BEGIN:VCARD\r\nVERSION:4.0\r\nFN:X\r\nX-FOO;TYPE=bar:baz\r\n\
        GENDER:F\r\nBDAY:1985-04\r\nEND:VCARD\r\n";

    let person = GpeoplePerson::from_vcard(vcard).unwrap().person;
    assert!(person.birthdays.is_empty());

    let stash = &person.client_data[0];
    assert_eq!(stash.key.as_deref(), Some(GPEOPLE_PERSON_STASH_KEY));
    assert_eq!(
        stash.value.as_deref(),
        Some("X-FOO;TYPE=bar:baz\nGENDER:F\nBDAY:1985-04")
    );

    let restored = person.to_vcard();
    assert!(restored.contains("X-FOO;TYPE=bar:baz\r\n"));
    assert!(restored.contains("GENDER:F\r\n"));
    assert!(restored.contains("BDAY:1985-04\r\n"));
    assert!(restored.ends_with("END:VCARD\r\n"));

    assert_eq!(GpeoplePerson::from_vcard(&restored).unwrap().person, person);
}

#[test]
fn a_year_less_birthday_round_trips_through_a_people_date() {
    let vcard = "BEGIN:VCARD\r\nVERSION:4.0\r\nFN:X\r\nBDAY:--0412\r\nEND:VCARD\r\n";

    let person = GpeoplePerson::from_vcard(vcard).unwrap().person;
    assert!(person.client_data.is_empty());
    assert_eq!(
        person.birthdays[0].date,
        Some(GpeopleDate {
            year: None,
            month: Some(4),
            day: Some(12),
        })
    );

    let restored = person.to_vcard();
    assert!(restored.contains("BDAY:--0412\r\n"));
    assert_eq!(GpeoplePerson::from_vcard(&restored).unwrap().person, person);
}

#[test]
fn a_people_birthday_with_year_zero_projects_year_less() {
    let person = GpeoplePerson {
        birthdays: vec![GpeopleBirthday {
            date: Some(GpeopleDate {
                year: Some(0),
                month: Some(1),
                day: Some(2),
            }),
            ..Default::default()
        }],
        ..Default::default()
    };

    assert!(person.to_vcard().contains("BDAY:--0102\r\n"));
}

#[test]
fn an_invalid_year_less_birthday_is_stashed() {
    let vcard = "BEGIN:VCARD\r\nVERSION:4.0\r\nFN:X\r\nBDAY:--1340\r\nEND:VCARD\r\n";

    let person = GpeoplePerson::from_vcard(vcard).unwrap().person;
    assert!(person.birthdays.is_empty());
    assert_eq!(person.client_data[0].value.as_deref(), Some("BDAY:--1340"));
}

#[test]
fn minted_props_project_and_consume() {
    let mut person = full_person();
    person.memberships = vec![GpeopleMembership {
        contact_group_membership: Some(GpeopleContactGroupMembership {
            contact_group_resource_name: Some("contactGroups/myContacts".into()),
            ..Default::default()
        }),
        ..Default::default()
    }];
    person.external_ids = vec![GpeopleExternalId {
        value: Some("42".into()),
        id_type: Some("account".into()),
        ..Default::default()
    }];

    // NOTE: memberships are structural addressbook data, not a minted
    // vendor property.
    let vcard = person.to_vcard();
    assert!(!vcard.contains("X-GOOGLE-MEMBERSHIP"));
    assert!(vcard.contains("X-GOOGLE-EXTERNAL-ID;TYPE=account:42\r\n"));

    // NOTE: the minted lines are consumed on the way back, so they
    // neither project nor reach the stash, and a legacy
    // X-GOOGLE-MEMBERSHIP line is dropped the same way.
    let legacy = vcard.replace(
        "END:VCARD",
        "X-GOOGLE-MEMBERSHIP:contactGroups/myContacts\r\nEND:VCARD",
    );
    let back = GpeoplePerson::from_vcard(&legacy).unwrap().person;
    assert!(back.memberships.is_empty());
    assert!(back.external_ids.is_empty());
    assert!(back.client_data.is_empty());
}

#[test]
fn changed_fields_tracks_the_stash() {
    let base = "BEGIN:VCARD\r\nVERSION:4.0\r\nFN:X\r\nEND:VCARD\r\n";
    let edited = "BEGIN:VCARD\r\nVERSION:4.0\r\nFN:X\r\nX-FOO:bar\r\nEND:VCARD\r\n";

    let fields = GpeoplePerson::from_vcard(edited)
        .unwrap()
        .person
        .changed_fields(&GpeoplePerson::from_vcard(base).unwrap().person);
    assert_eq!(fields, vec![GpeoplePersonField::ClientData]);
}

#[test]
fn a_new_stash_keeps_none_of_the_lines_it_drops() {
    let base = "BEGIN:VCARD\r\nVERSION:4.0\r\nUID:urn:uuid:4fbe8971\r\nFN:X\r\n\
        X-CUSTOM-FIELD:abc\r\nEND:VCARD\r\n";
    let base = GpeoplePerson::from_vcard(base).unwrap().person;

    let edited = "BEGIN:VCARD\r\nVERSION:4.0\r\nUID:urn:uuid:4fbe8971\r\nFN:X\r\n\
        END:VCARD\r\n";
    let edited = GpeoplePerson::from_vcard(edited).unwrap().person;
    assert_eq!(edited.unremovable_properties(&base), Vec::<String>::new());

    let bare = "BEGIN:VCARD\r\nVERSION:4.0\r\nFN:X\r\nEND:VCARD\r\n";
    let bare = GpeoplePerson::from_vcard(bare).unwrap().person;
    assert_eq!(
        bare.unremovable_properties(&base),
        vec!["UID", "X-CUSTOM-FIELD"]
    );
}

#[test]
fn stash_skips_oversized_lines() {
    let photo = format!("PHOTO:data:image/jpeg;base64,{}", "A".repeat(10_000));
    let vcard =
        format!("BEGIN:VCARD\r\nVERSION:4.0\r\nFN:X\r\n{photo}\r\nX-FOO:bar\r\nEND:VCARD\r\n");

    let person = GpeoplePerson::from_vcard(&vcard).unwrap().person;
    assert_eq!(person.client_data[0].value.as_deref(), Some("X-FOO:bar"));
}

#[test]
fn a_vcard_uid_rides_the_stash_and_wins_over_the_person_id() {
    let vcard = "BEGIN:VCARD\r\nVERSION:4.0\r\nUID:urn:uuid:4fbe8971\r\n\
        FN:Jane Doe\r\nEND:VCARD\r\n";

    let mut person = GpeoplePerson::from_vcard(vcard).unwrap().person;
    // NOTE: what People hands back after the create: its own resource
    // name, and the stash it was given.
    person.resource_name = "people/c123".into();

    assert_eq!(person.stashed_uid().as_deref(), Some("urn:uuid:4fbe8971"));
    let vcard = person.to_vcard();
    assert!(vcard.contains("UID:urn:uuid:4fbe8971\r\n"));
    assert!(!vcard.contains("UID:c123"));
}

#[test]
fn a_person_google_created_mints_its_uid_from_the_person_id() {
    let person = GpeoplePerson {
        resource_name: "people/c123".into(),
        ..Default::default()
    };

    assert_eq!(person.stashed_uid(), None);
    assert!(person.to_vcard().contains("UID:c123\r\n"));
}

#[test]
fn stash_keeps_a_folded_property_whole() {
    let long = format!("X-CUSTOM-FIELD:{}", "abcdefghij".repeat(15));
    let vcard = format!(
        "BEGIN:VCARD\r\nVERSION:4.0\r\nFN:X\r\n{}\r\n {}\r\n {}\r\nX-SHORT:kept\r\n\
         END:VCARD\r\n",
        &long[..75],
        &long[75..149],
        &long[149..],
    );

    let person = GpeoplePerson::from_vcard(&vcard).unwrap().person;
    assert_eq!(
        person.client_data[0].value,
        Some(format!("{long}\nX-SHORT:kept"))
    );

    let restored = person.to_vcard().replace("\r\n ", "");
    assert!(restored.contains(&format!("\r\n{long}\r\nX-SHORT:kept\r\n")));
}

#[test]
fn a_folded_uid_rides_the_stash_whole() {
    let uid = "040000008200E00074C5B7101A82E00800000000".repeat(3);
    let vcard = format!(
        "BEGIN:VCARD\r\nVERSION:4.0\r\nUID:{}\r\n {}\r\nFN:X\r\nEND:VCARD\r\n",
        &uid[..71],
        &uid[71..],
    );

    let person = GpeoplePerson::from_vcard(&vcard).unwrap().person;
    assert_eq!(person.stashed_uid(), Some(uid));
}

#[test]
fn a_line_break_in_a_url_adds_no_vcard_line() {
    let mut person = full_person();
    person.urls[0].value = Some("https://doe.org/\r\nTEL:+339999\nX-INJECTED:1".into());

    let vcard = person.to_vcard();
    let back = GpeoplePerson::from_vcard(&vcard).unwrap().person;
    assert_eq!(back.phone_numbers, person.phone_numbers);
    assert_eq!(back.client_data, []);

    assert!(vcard.contains("URL:https://doe.org/%0D%0ATEL:+339999%0AX-INJECTED:1\r\n"));
}

#[test]
fn a_line_break_in_an_im_client_adds_no_vcard_line() {
    let mut person = full_person();
    person.im_clients[0].username = Some("jane\r\nTEL:+339999".into());
    person.im_clients[0].protocol = Some("xmpp\nX-INJECTED:1".into());

    let vcard = person.to_vcard();
    let back = GpeoplePerson::from_vcard(&vcard).unwrap().person;
    assert_eq!(back.phone_numbers, person.phone_numbers);
    assert_eq!(back.client_data, []);

    assert!(vcard.contains("IMPP:xmpp%0AX-INJECTED:1:jane%0D%0ATEL:+339999\r\n"));
}

#[test]
fn a_nameless_person_stashes_no_empty_fn() {
    let person = GpeoplePerson::default();

    let once = GpeoplePerson::from_vcard(&person.to_vcard())
        .unwrap()
        .person;
    assert_eq!(once.client_data, []);

    let stored = stashed("FN:\nFN:\nX-FOO:bar".into());
    let vcard = stored.to_vcard();
    assert_eq!(vcard.matches("FN:").count(), 1, "{vcard}");
    assert!(vcard.contains("X-FOO:bar\r\n"));
}

/// A person as People holds it, with what a vCard cannot show.
fn server_person() -> GpeoplePerson {
    let primary = Some(GpeopleFieldMetadata {
        primary: Some(true),
        ..Default::default()
    });

    GpeoplePerson {
        resource_name: "people/c1".into(),
        names: vec![GpeopleName {
            metadata: primary.clone(),
            display_name: Some("Jane Doe".into()),
            unstructured_name: Some("Jane Doe".into()),
            family_name: Some("Doe".into()),
            given_name: Some("Jane".into()),
            phonetic_given_name: Some("Djayn".into()),
            ..Default::default()
        }],
        nicknames: vec![GpeopleNickname {
            value: Some("Janie".into()),
            nickname_type: Some(GpeopleNicknameType::ShortName),
            ..Default::default()
        }],
        email_addresses: vec![
            GpeopleEmailAddress {
                metadata: primary.clone(),
                value: Some("jane@doe.org".into()),
                email_type: Some("home".into()),
                formatted_type: Some("Home".into()),
                ..Default::default()
            },
            GpeopleEmailAddress {
                value: Some("jane@school.edu".into()),
                email_type: Some("School".into()),
                display_name: Some("Jane at school".into()),
                ..Default::default()
            },
        ],
        im_clients: vec![GpeopleImClient {
            username: Some("jane".into()),
            protocol: Some("xmpp".into()),
            im_type: Some("work".into()),
            ..Default::default()
        }],
        phone_numbers: vec![
            GpeoplePhoneNumber {
                value: Some("+331111".into()),
                canonical_form: Some("+331111".into()),
                phone_type: Some("mobile".into()),
                ..Default::default()
            },
            GpeoplePhoneNumber {
                value: Some("+332222".into()),
                phone_type: Some("workFax".into()),
                ..Default::default()
            },
        ],
        addresses: vec![GpeopleAddress {
            street_address: Some("12 Main St".into()),
            city: Some("Paris".into()),
            country_code: Some("FR".into()),
            address_type: Some("other".into()),
            ..Default::default()
        }],
        organizations: vec![
            GpeopleOrganization {
                name: Some("ACME".into()),
                title: Some("Boss".into()),
                job_description: Some("Runs it".into()),
                start_date: Some(GpeopleDate {
                    year: Some(2020),
                    month: Some(1),
                    day: Some(1),
                }),
                ..Default::default()
            },
            GpeopleOrganization {
                name: Some("Old Corp".into()),
                title: Some("Intern".into()),
                ..Default::default()
            },
        ],
        occupations: vec![
            GpeopleOccupation {
                value: Some("Engineer".into()),
                ..Default::default()
            },
            GpeopleOccupation {
                value: Some("Pilot".into()),
                ..Default::default()
            },
        ],
        urls: vec![GpeopleUrl {
            value: Some("https://doe.org".into()),
            url_type: Some("blog".into()),
            ..Default::default()
        }],
        birthdays: vec![GpeopleBirthday {
            date: Some(GpeopleDate {
                year: Some(1983),
                month: Some(4),
                day: Some(1),
            }),
            text: Some("April fools".into()),
            ..Default::default()
        }],
        biographies: vec![GpeopleBiography {
            metadata: primary,
            value: Some("a note".into()),
            content_type: Some(GpeopleContentType::TextPlain),
        }],
        relations: vec![
            GpeopleRelation {
                person: Some("John Doe".into()),
                relation_type: Some("spouse".into()),
                formatted_type: Some("Spouse".into()),
                ..Default::default()
            },
            GpeopleRelation {
                person: Some("Ann".into()),
                relation_type: Some("mother".into()),
                ..Default::default()
            },
            GpeopleRelation {
                person: Some("Bob".into()),
                relation_type: Some("assistant".into()),
                ..Default::default()
            },
        ],
        client_data: vec![
            GpeopleClientData {
                key: Some("other.app".into()),
                value: Some("kept".into()),
                ..Default::default()
            },
            GpeopleClientData {
                key: Some(GPEOPLE_PERSON_STASH_KEY.into()),
                value: Some("UID:urn:uuid:4fbe8971\nX-FOO:bar".into()),
                ..Default::default()
            },
        ],
        ..Default::default()
    }
}

/// The update sent for `current` once `from` became `to` in its vCard.
fn update(
    current: &GpeoplePerson,
    from: &str,
    to: &str,
) -> (GpeoplePerson, Vec<GpeoplePersonField>) {
    let vcard = current.to_vcard();
    assert!(vcard.contains(from), "{vcard}");

    let edited = vcard.replace(from, to);
    let mut person = GpeoplePerson::from_vcard(&edited).unwrap().person;
    let base = GpeoplePerson::from_vcard(&vcard).unwrap().person;
    let fields = person.changed_fields(&base);
    person.merge_unprojected(current, &fields);

    (person, fields)
}

#[test]
fn an_update_keeps_the_entries_the_vcard_cannot_show() {
    let current = server_person();

    let (person, fields) = update(&current, ":John Doe\r\n", ":Johnny Doe\r\n");
    assert_eq!(fields, [GpeoplePersonField::Relations]);
    assert_eq!(
        person.relations,
        [
            GpeopleRelation {
                person: Some("Johnny Doe".into()),
                ..current.relations[0].clone()
            },
            current.relations[1].clone(),
            current.relations[2].clone(),
        ]
    );

    let (person, fields) = update(&current, "ROLE:Engineer\r\n", "ROLE:Writer\r\n");
    assert_eq!(fields, [GpeoplePersonField::Occupations]);
    assert_eq!(person.occupations[0].value.as_deref(), Some("Writer"));
    assert_eq!(person.occupations[1..], current.occupations[1..]);
}

#[test]
fn an_update_keeps_the_sub_fields_the_vcard_cannot_show() {
    let current = server_person();

    let (person, fields) = update(&current, "TITLE:Boss\r\n", "TITLE:Chief\r\n");
    assert_eq!(fields, [GpeoplePersonField::Organizations]);
    assert_eq!(
        person.organizations,
        [
            GpeopleOrganization {
                title: Some("Chief".into()),
                ..current.organizations[0].clone()
            },
            current.organizations[1].clone(),
        ]
    );

    let (person, fields) = update(&current, "FN:Jane Doe\r\n", "FN:Janet Doe\r\n");
    assert_eq!(fields, [GpeoplePersonField::Names]);
    assert_eq!(
        person.names,
        [GpeopleName {
            unstructured_name: Some("Janet Doe".into()),
            ..current.names[0].clone()
        }]
    );

    let (person, fields) = update(&current, "BDAY:1983-04-01", "BDAY:1984-04-01");
    assert_eq!(fields, [GpeoplePersonField::Birthdays]);
    assert_eq!(person.birthdays[0].text, current.birthdays[0].text);
    assert_eq!(person.birthdays[0].date.as_ref().unwrap().year, Some(1984));
}

#[test]
fn an_update_keeps_a_type_the_vcard_cannot_show() {
    let current = server_person();

    let (person, fields) = update(&current, "END:VCARD", "EMAIL:new@doe.org\r\nEND:VCARD");
    assert_eq!(fields, [GpeoplePersonField::EmailAddresses]);
    assert_eq!(person.email_addresses[..2], current.email_addresses[..]);
    assert_eq!(
        person.email_addresses[2],
        GpeopleEmailAddress {
            value: Some("new@doe.org".into()),
            ..Default::default()
        }
    );

    let (person, fields) = update(&current, ":+331111\r\n", ":+339999\r\n");
    assert_eq!(fields, [GpeoplePersonField::PhoneNumbers]);
    assert_eq!(
        person.phone_numbers,
        [
            GpeoplePhoneNumber {
                value: Some("+339999".into()),
                ..current.phone_numbers[0].clone()
            },
            current.phone_numbers[1].clone(),
        ]
    );
}

#[test]
fn an_update_takes_the_type_the_vcard_changed() {
    let current = server_person();

    let (person, _) = update(&current, "EMAIL;TYPE=home:", "EMAIL;TYPE=work:");
    assert_eq!(
        person.email_addresses[0].email_type.as_deref(),
        Some("work")
    );
    assert_eq!(person.email_addresses[1], current.email_addresses[1]);

    let (person, _) = update(&current, "EMAIL:jane@school", "EMAIL;TYPE=home:jane@school");
    assert_eq!(
        person.email_addresses,
        [
            current.email_addresses[0].clone(),
            GpeopleEmailAddress {
                email_type: Some("home".into()),
                ..current.email_addresses[1].clone()
            },
        ]
    );

    let (person, _) = update(&current, "TEL;TYPE=cell:", "TEL:");
    assert_eq!(person.phone_numbers[0].phone_type, None);
    assert_eq!(person.phone_numbers[1], current.phone_numbers[1]);
}

#[test]
fn an_update_removes_what_the_vcard_removed() {
    let current = server_person();

    let (person, fields) = update(&current, "EMAIL:jane@school.edu\r\n", "");
    assert_eq!(fields, [GpeoplePersonField::EmailAddresses]);
    assert_eq!(person.email_addresses, current.email_addresses[..1]);

    let spouse = "RELATED;TYPE=spouse;VALUE=text:John Doe\r\n";
    let (person, fields) = update(&current, spouse, "");
    assert_eq!(fields, [GpeoplePersonField::Relations]);
    assert_eq!(person.relations, current.relations[1..]);

    let (person, fields) = update(&current, "BDAY:1983-04-01\r\n", "");
    assert_eq!(fields, [GpeoplePersonField::Birthdays]);
    assert_eq!(person.birthdays, []);
}

#[test]
fn the_one_entry_edited_keeps_its_sub_fields() {
    let current = server_person();

    let (person, fields) = update(&current, "URL:https://doe.org", "URL:https://doe.example");
    assert_eq!(fields, [GpeoplePersonField::Urls]);
    assert_eq!(
        person.urls,
        [GpeopleUrl {
            value: Some("https://doe.example".into()),
            ..current.urls[0].clone()
        }]
    );

    let (person, fields) = update(&current, "12 Main St", "13 Main St");
    assert_eq!(fields, [GpeoplePersonField::Addresses]);
    assert_eq!(
        person.addresses,
        [GpeopleAddress {
            street_address: Some("13 Main St".into()),
            ..current.addresses[0].clone()
        }]
    );

    let (person, fields) = update(&current, "IMPP:xmpp:jane", "IMPP:sip:jane");
    assert_eq!(fields, [GpeoplePersonField::ImClients]);
    assert_eq!(
        person.im_clients,
        [GpeopleImClient {
            protocol: Some("sip".into()),
            ..current.im_clients[0].clone()
        }]
    );
}

#[test]
fn two_entries_edited_at_once_are_new_entries() {
    let mut current = server_person();
    current.urls.push(GpeopleUrl {
        value: Some("https://jane.example".into()),
        url_type: Some("profile".into()),
        ..Default::default()
    });

    let (person, _) = update(&current, "URL:https://", "URL:http://");
    let values: Vec<_> = person.urls.iter().map(|url| url.value.as_deref()).collect();
    assert_eq!(
        values,
        [Some("http://doe.org"), Some("http://jane.example")]
    );
    assert_eq!(person.urls[0].url_type, None);
    assert_eq!(person.urls[1].url_type, None);
}

#[test]
fn an_update_keeps_the_client_data_of_others() {
    let current = server_person();

    let (person, fields) = update(&current, "X-FOO:bar", "X-FOO:baz");
    assert_eq!(fields, [GpeoplePersonField::ClientData]);
    assert_eq!(
        person.client_data,
        [
            GpeopleClientData {
                key: Some(GPEOPLE_PERSON_STASH_KEY.into()),
                value: Some("UID:urn:uuid:4fbe8971\nX-FOO:baz".into()),
                ..Default::default()
            },
            current.client_data[0].clone(),
        ]
    );
}

#[test]
fn an_unedited_vcard_erases_nothing_under_the_widest_mask() {
    let mut current = server_person();
    current.birthdays[0].date.as_mut().unwrap().year = None;
    current.biographies.insert(
        0,
        GpeopleBiography {
            value: Some("<b>a profile</b>".into()),
            content_type: Some(GpeopleContentType::TextHtml),
            ..Default::default()
        },
    );
    current.relations.rotate_left(1);

    let mut person = GpeoplePerson::from_vcard(&current.to_vcard())
        .unwrap()
        .person;
    assert_eq!(person.changed_fields(&person.clone()), []);
    person.merge_unprojected(&current, MANAGED);

    macro_rules! assert_kept {
        ($($list:ident),+) => {$(
            assert_eq!(person.$list.len(), current.$list.len(), stringify!($list));
            for entry in &current.$list {
                assert!(person.$list.contains(entry), "{entry:?}");
            }
        )+};
    }

    assert_kept!(
        addresses,
        birthdays,
        client_data,
        email_addresses,
        im_clients,
        names,
        nicknames,
        occupations,
        organizations,
        phone_numbers,
        relations,
        urls
    );

    // NOTE: an update cannot touch the HTML one, which a profile owns.
    assert_eq!(person.biographies, current.biographies[1..]);

    let once = person.clone();
    person.merge_unprojected(&current, MANAGED);
    assert_eq!(person, once);
}

#[test]
fn a_field_outside_the_mask_is_left_alone() {
    let current = server_person();
    let vcard = current.to_vcard();

    let mut person = GpeoplePerson::from_vcard(&vcard).unwrap().person;
    let projected = person.clone();
    person.merge_unprojected(&current, &[GpeoplePersonField::Urls]);

    assert_eq!(person.urls, current.urls);
    assert_eq!(person.relations, projected.relations);
    assert_eq!(person.email_addresses, projected.email_addresses);
}

#[test]
fn an_unknown_enum_value_stays_on_its_entry_and_out_of_the_vcard() {
    let source = Some(GpeopleFieldMetadata {
        source: Some(GpeopleSource {
            source_type: Some(GpeopleSourceType::Unknown),
            id: "1".into(),
            ..Default::default()
        }),
        ..Default::default()
    });

    let mut current = server_person();
    current.nicknames[0].nickname_type = Some(GpeopleNicknameType::Unknown);
    current.nicknames[0].metadata = source.clone();
    current.email_addresses[1].metadata = source;
    current.biographies[0].content_type = Some(GpeopleContentType::Unknown);
    current.misc_keywords = vec![GpeopleMiscKeyword {
        value: Some("vip".into()),
        keyword_type: Some(GpeopleMiscKeywordType::Unknown),
        ..Default::default()
    }];

    let vcard = current.to_vcard();
    assert!(vcard.contains("X-GOOGLE-MISC-KEYWORD:vip\r\n"), "{vcard}");
    assert!(!vcard.to_lowercase().contains("unknown"), "{vcard}");

    let mut person = GpeoplePerson::from_vcard(&vcard).unwrap().person;
    person.merge_unprojected(&current, MANAGED);
    assert_eq!(person.nicknames, current.nicknames);
    assert_eq!(person.email_addresses, current.email_addresses);
    assert_eq!(person.biographies, current.biographies);

    let (person, fields) = update(&current, "NICKNAME:Janie", "NICKNAME:Jay");
    assert_eq!(fields, [GpeoplePersonField::Nicknames]);
    assert_eq!(
        person.nicknames,
        [GpeopleNickname {
            value: Some("Jay".into()),
            ..current.nicknames[0].clone()
        }]
    );

    let (person, fields) = update(&current, "NOTE:a note", "NOTE:another note");
    assert_eq!(fields, [GpeoplePersonField::Biographies]);
    assert_eq!(
        person.biographies,
        [GpeopleBiography {
            value: Some("another note".into()),
            ..current.biographies[0].clone()
        }]
    );
}

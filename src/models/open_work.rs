// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! What is still open in the books, shown on Overzicht and when the penningmeester hands over
//! (docs/ARCHITECTURE.md 4.9, #1378).

use laravel::auth::Authorizable;
use laravel::prelude::*;
use laravel::time::civil::Date;
use opencash_money::Cents;
use serde::Serialize;

use crate::models::relatie::open_items;
use crate::models::{
    Account, BankAccount, BankLine, BoekjaarState, Boekjaren, Concept, Declaratie, DeclaratiePolicy, Document,
    JaarstukkenTerm, LedgerPolicy, Locale, RecurringBooking, RoleKind, User,
};

/// One line of what is still open, with the list it links to.
#[derive(Debug, Serialize)]
pub struct OpenItem {
    pub href: String,
    #[serde(flatten)]
    pub work: OpenWork,
}

/// What a line of [`OpenItem`] counts or names.
#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum OpenWork {
    BankLines {
        count: u64,
    },
    Beoordelen {
        count: u64,
    },
    Uitbetalen {
        count: u64,
    },
    Documenten {
        count: u64,
    },
    /// The user's own concepten, which stay with a handed-over account.
    Concepten {
        count: u64,
    },
    /// The rows of Openstaande posten today with their totals.
    OpenPosten {
        count: u64,
        receivable: Cents,
        payable: Cents,
    },
    /// A bank account with its last balance; `statement` is `None` before the first statement.
    Bank {
        name: String,
        statement: Option<Date>,
        difference: Option<Cents>,
        gap: bool,
    },
    /// A boekjaar that ended and is not closed yet, with the day its jaarstukken are due.
    Boekjaar {
        label: String,
        due: Date,
    },
}

impl OpenItem {
    /// Lists what is open in `user`'s vereniging on `today`, each line only when its list opens
    /// for `user`, as the menu shows it; nothing for a user who does not read the books.
    ///
    /// # Errors
    ///
    /// Returns the database's error, a [`KeyError`](crate::encryption::KeyError) when an account
    /// name does not decrypt, and an error for a sum out of range.
    // NOTE: owner, 2026-12-19 and 2026-12-21: figures with links, no checklist, nothing blocks.
    pub async fn of(user: &User, today: Date, locale: Locale) -> laravel::Result<Vec<Self>> {
        let item = |href: &str, work| Self {
            href: href.to_owned(),
            work,
        };
        if !user.can(LedgerPolicy::view, ()).await? {
            return Ok(Vec::new());
        }
        let vereniging = user.vereniging_id;
        let treasurer = user
            .role()
            .await?
            .is_some_and(|role| matches!(role.kind, RoleKind::Penningmeester | RoleKind::AspirantPenningmeester));
        let mut open = Vec::new();
        if treasurer {
            let mut count = BankLine::count_waiting(vereniging).await?;
            if user.can(LedgerPolicy::configure, ()).await? {
                let due = RecurringBooking::due(vereniging, today).await?.len();
                count = count.checked_add(u64::try_from(due)?).or_abort(500)?;
            }
            open.push(item("/te-verwerken", OpenWork::BankLines { count }));
        }
        if user.can(DeclaratiePolicy::view_any, ()).await? {
            open.push(item(
                "/declaraties/beoordelen",
                OpenWork::Beoordelen {
                    count: Declaratie::count_waiting(vereniging).await?,
                },
            ));
        }
        open.push(item(
            "/declaraties/uitbetalen",
            OpenWork::Uitbetalen {
                count: Declaratie::count_approved(vereniging).await?,
            },
        ));
        open.push(item(
            "/documenten",
            OpenWork::Documenten {
                count: Document::unlinked(vereniging).await?,
            },
        ));
        if user.can(LedgerPolicy::book, ()).await? {
            open.push(item(
                "/boekingen/concepten",
                OpenWork::Concepten {
                    count: Concept::count_of(user).await?,
                },
            ));
        }
        let (mut count, mut receivable, mut payable) = (0, Cents::ZERO, Cents::ZERO);
        for line in open_items(vereniging, today).await?.into_values() {
            if !line.settled() {
                count += 1;
                receivable = receivable.checked_add(Cents::new(line.receivable)?)?;
                payable = payable.checked_add(Cents::new(line.payable)?)?;
            }
        }
        open.push(item(
            "/rapporten/openstaande-posten",
            OpenWork::OpenPosten {
                count,
                receivable,
                payable,
            },
        ));
        open.retain(|item| item.work.count() != Some(0));

        if treasurer {
            for bank in BankAccount::of(vereniging).await? {
                let account = Account::query()
                    .filter(Account::vereniging_id.eq(vereniging) & Account::id.eq(bank.account_id))
                    .first_or_fail()
                    .await?;
                let (name, name_en) = account.names().await?;
                let reconciliation = bank.reconciliation().await?;
                open.push(Self {
                    href: format!("/te-verwerken?rekening={}", bank.id),
                    work: OpenWork::Bank {
                        name: format!(
                            "{} {}",
                            account.number,
                            match locale {
                                Locale::Nl => name,
                                Locale::En => name_en,
                            }
                        ),
                        statement: reconciliation.as_ref().map(|found| found.statement),
                        difference: reconciliation
                            .as_ref()
                            .map(|found| found.difference)
                            .filter(|&difference| difference != Cents::ZERO),
                        gap: reconciliation.is_some_and(|found| found.gap),
                    },
                });
            }
        }
        for boekjaar in Boekjaren::all(vereniging).await?.iter().rev() {
            if boekjaar.state == BoekjaarState::Open && boekjaar.ends_on < today {
                open.push(Self {
                    href: format!("/jaarafsluiting?boekjaar={}", boekjaar.id),
                    work: OpenWork::Boekjaar {
                        label: boekjaar.label(),
                        due: JaarstukkenTerm::of(boekjaar).await?.due,
                    },
                });
            }
        }

        Ok(open)
    }
}

impl OpenWork {
    /// Returns the number a line counts, `None` for one that names a bank account or a boekjaar.
    #[must_use]
    pub fn count(&self) -> Option<u64> {
        match self {
            Self::BankLines { count }
            | Self::Beoordelen { count }
            | Self::Uitbetalen { count }
            | Self::Documenten { count }
            | Self::Concepten { count }
            | Self::OpenPosten { count, .. } => Some(*count),
            Self::Bank { .. } | Self::Boekjaar { .. } => None,
        }
    }
}

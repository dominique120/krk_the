use std::collections::{HashMap, hash_map::Entry};

use crate::money::{Money, zero};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PaymentKind {
    Deposit,
    Withdrawal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DisputeState {
    Normal,
    Disputed,
    ChargedBack,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum DisputeAction {
    Dispute,
    Resolve,
    Chargeback,
}

#[derive(Debug)]
pub(crate) struct Account {
    held: Money,
    available: Money,
    locked: bool,
}

impl Account {
    fn new() -> Self {
        Self {
            held: zero(),
            available: zero(),
            locked: false,
        }
    }

    pub(crate) fn held(&self) -> &Money {
        &self.held
    }

    pub(crate) fn available(&self) -> &Money {
        &self.available
    }

    pub(crate) fn total(&self) -> Money {
        self.held
            .add(self.available)
            .expect("account balances always use the same asset")
    }

    pub(crate) fn is_locked(&self) -> bool {
        self.locked
    }

    fn deposit(&mut self, amount: Money) -> bool {
        let Ok(available) = self.available.add(amount) else {
            return false;
        };
        self.available = available;
        true
    }

    fn withdraw(&mut self, amount: Money) -> bool {
        let Ok(available) = self.available.sub(amount) else {
            return false;
        };

        if available.is_negative() {
            return false;
        }

        self.available = available;
        true
    }

    fn dispute(&mut self, amount: Money) -> bool {
        let Ok(available) = self.available.sub(amount) else {
            return false;
        };
        let Ok(held) = self.held.add(amount) else {
            return false;
        };

        self.available = available;
        self.held = held;
        true
    }

    fn resolve(&mut self, amount: Money) -> bool {
        let Ok(held) = self.held.sub(amount) else {
            return false;
        };
        let Ok(available) = self.available.add(amount) else {
            return false;
        };

        self.held = held;
        self.available = available;
        true
    }

    fn chargeback(&mut self, amount: Money) -> bool {
        let Ok(held) = self.held.sub(amount) else {
            return false;
        };

        self.held = held;
        self.locked = true;
        true
    }
}

#[derive(Debug, Clone, Copy)]
struct Transaction {
    client: u16,
    amount: Money,
    applied: bool,
    dispute_state: DisputeState,
}

#[derive(Default)]
pub(crate) struct Core {
    accounts: HashMap<u16, Account>,
    transactions: HashMap<u32, Transaction>,
}

impl Core {
    pub(crate) fn process_payment(
        &mut self,
        tx_id: u32,
        client: u16,
        operation: PaymentKind,
        amount: Money,
    ) {
        let Entry::Vacant(entry) = self.transactions.entry(tx_id) else {
            return;
        };

        let account = self.accounts.entry(client).or_insert_with(Account::new);
        let applied = !account.locked
            && match operation {
                PaymentKind::Deposit => account.deposit(amount),
                PaymentKind::Withdrawal => account.withdraw(amount),
            };

        // A transaction ID is consumed even when a payment fails or the account is locked.
        entry.insert(Transaction {
            client,
            amount,
            applied,
            dispute_state: DisputeState::Normal,
        });
    }

    pub(crate) fn apply_dispute_action(&mut self, client: u16, tx_id: u32, action: DisputeAction) {
        let Some(tx) = self.transactions.get_mut(&tx_id) else {
            return;
        };
        if tx.client != client {
            return;
        }

        let next_state = match action {
            DisputeAction::Dispute if tx.applied && tx.dispute_state == DisputeState::Normal => {
                DisputeState::Disputed
            }
            DisputeAction::Resolve if tx.dispute_state == DisputeState::Disputed => {
                DisputeState::Normal
            }
            DisputeAction::Chargeback if tx.dispute_state == DisputeState::Disputed => {
                DisputeState::ChargedBack
            }
            _ => return,
        };

        let Some(account) = self.accounts.get_mut(&client) else {
            return;
        };
        if account.locked {
            return;
        }

        let applied = match action {
            DisputeAction::Dispute => account.dispute(tx.amount),
            DisputeAction::Resolve => account.resolve(tx.amount),
            DisputeAction::Chargeback => account.chargeback(tx.amount),
        };
        if applied {
            tx.dispute_state = next_state;
        }
    }

    pub(crate) fn accounts(&self) -> impl Iterator<Item = (&u16, &Account)> {
        self.accounts.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::money::parse_decimal;

    fn money(value: &str) -> Money {
        parse_decimal(value).unwrap()
    }

    fn payment(core: &mut Core, tx_id: u32, client: u16, operation: PaymentKind, amount: &str) {
        core.process_payment(tx_id, client, operation, money(amount));
    }

    fn assert_account(core: &Core, client: u16, available: &str, held: &str, locked: bool) {
        let account = core.accounts.get(&client).unwrap();
        let available = money(available);
        let held = money(held);

        assert_eq!(account.available(), &available);
        assert_eq!(account.held(), &held);
        assert_eq!(account.total(), available.add(held).unwrap());
        assert_eq!(account.is_locked(), locked);
    }

    #[test]
    fn withdrawal_dispute_lifecycle_follows_the_specified_balance_movements() {
        let mut core = Core::default();
        payment(&mut core, 1, 1, PaymentKind::Deposit, "10");
        payment(&mut core, 2, 1, PaymentKind::Withdrawal, "4");
        core.apply_dispute_action(1, 2, DisputeAction::Dispute);
        core.apply_dispute_action(1, 2, DisputeAction::Resolve);
        core.apply_dispute_action(1, 2, DisputeAction::Dispute);
        core.apply_dispute_action(1, 2, DisputeAction::Chargeback);
        payment(&mut core, 3, 1, PaymentKind::Deposit, "5");

        assert_account(&core, 1, "2", "0", true);
    }

    #[test]
    fn deposit_dispute_lifecycle_follows_the_specified_balance_movements() {
        let mut core = Core::default();
        payment(&mut core, 1, 1, PaymentKind::Deposit, "10");

        core.apply_dispute_action(1, 1, DisputeAction::Dispute);
        assert_account(&core, 1, "0", "10", false);

        core.apply_dispute_action(1, 1, DisputeAction::Resolve);
        assert_account(&core, 1, "10", "0", false);

        core.apply_dispute_action(1, 1, DisputeAction::Dispute);
        core.apply_dispute_action(1, 1, DisputeAction::Chargeback);
        assert_account(&core, 1, "0", "0", true);
    }

    #[test]
    fn failed_withdrawal_consumes_its_transaction_id() {
        let mut core = Core::default();
        payment(&mut core, 1, 1, PaymentKind::Withdrawal, "10");
        payment(&mut core, 1, 1, PaymentKind::Deposit, "20");

        assert_account(&core, 1, "0", "0", false);
    }

    #[test]
    fn successfully_applied_deposits_and_withdrawals_can_be_disputed() {
        let mut core = Core::default();
        payment(&mut core, 1, 1, PaymentKind::Deposit, "10");
        core.apply_dispute_action(1, 1, DisputeAction::Dispute);
        payment(&mut core, 2, 2, PaymentKind::Deposit, "10");
        payment(&mut core, 3, 2, PaymentKind::Withdrawal, "4");
        core.apply_dispute_action(2, 3, DisputeAction::Dispute);
        payment(&mut core, 4, 3, PaymentKind::Withdrawal, "100");
        core.apply_dispute_action(3, 4, DisputeAction::Dispute);

        assert_account(&core, 1, "0", "10", false);
        assert_account(&core, 2, "2", "4", false);
        assert_account(&core, 3, "0", "0", false);
    }

    #[test]
    fn duplicate_transaction_ids_are_global_across_clients() {
        let mut core = Core::default();
        payment(&mut core, 1, 1, PaymentKind::Deposit, "10");
        payment(&mut core, 1, 2, PaymentKind::Deposit, "20");

        assert_account(&core, 1, "10", "0", false);
        assert!(!core.accounts.contains_key(&2));
    }

    #[test]
    fn dispute_state_machine_ignores_invalid_transitions() {
        let mut core = Core::default();
        payment(&mut core, 1, 1, PaymentKind::Deposit, "20");
        payment(&mut core, 2, 1, PaymentKind::Withdrawal, "10");

        core.apply_dispute_action(1, 2, DisputeAction::Resolve);
        core.apply_dispute_action(1, 2, DisputeAction::Chargeback);
        assert_account(&core, 1, "10", "0", false);

        core.apply_dispute_action(1, 2, DisputeAction::Dispute);
        core.apply_dispute_action(1, 2, DisputeAction::Dispute);
        assert_account(&core, 1, "0", "10", false);

        core.apply_dispute_action(1, 2, DisputeAction::Resolve);
        core.apply_dispute_action(1, 2, DisputeAction::Resolve);
        assert_account(&core, 1, "10", "0", false);

        core.apply_dispute_action(1, 2, DisputeAction::Dispute);
        core.apply_dispute_action(1, 2, DisputeAction::Chargeback);
        core.apply_dispute_action(1, 2, DisputeAction::Resolve);
        core.apply_dispute_action(1, 2, DisputeAction::Dispute);

        assert_account(&core, 1, "0", "0", true);
    }

    #[test]
    fn disputing_a_withdrawal_can_make_available_negative() {
        let mut core = Core::default();
        payment(&mut core, 1, 1, PaymentKind::Deposit, "10");
        payment(&mut core, 2, 1, PaymentKind::Withdrawal, "7");
        core.apply_dispute_action(1, 2, DisputeAction::Dispute);

        assert_account(&core, 1, "-4", "7", false);
    }

    #[test]
    fn locked_accounts_ignore_later_payments() {
        let mut core = Core::default();
        payment(&mut core, 1, 1, PaymentKind::Deposit, "10");
        payment(&mut core, 2, 1, PaymentKind::Withdrawal, "4");
        core.apply_dispute_action(1, 2, DisputeAction::Dispute);
        core.apply_dispute_action(1, 2, DisputeAction::Chargeback);
        payment(&mut core, 3, 1, PaymentKind::Deposit, "100");
        payment(&mut core, 4, 1, PaymentKind::Withdrawal, "1");

        assert_account(&core, 1, "2", "0", true);
    }

    #[test]
    fn balance_overflow_is_ignored_without_corrupting_the_account() {
        let mut core = Core::default();
        payment(
            &mut core,
            1,
            1,
            PaymentKind::Deposit,
            "922337203685477.5807",
        );
        payment(&mut core, 2, 1, PaymentKind::Deposit, "0.0001");

        assert_account(&core, 1, "922337203685477.5807", "0", false);
    }
}

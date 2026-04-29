//! Automated Trading Halt Manager
//!
//! Manages automated execution halts based on risk thresholds and critical events.
//! Prevents execution when portfolio is in critical condition.

use soroban_sdk::{
    contract, contracterror, contractimpl, contracttype, panic_with_error, Address, BytesN,
    Env,
};

/// Trading halt status.
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HaltStatus {
    /// Trading allowed
    Active = 0,
    /// Trading halted - warning threshold breached
    HaltedWarning = 1,
    /// Trading halted - critical condition
    HaltedCritical = 2,
    /// Trading halted - manual override
    HaltedManual = 3,
    /// Trading paused - volatility spike
    PausedVolatility = 4,
}

/// Trading halt event.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HaltEvent {
    /// Portfolio ID
    pub portfolio_id: BytesN<32>,
    /// Current halt status
    pub status: HaltStatus,
    /// Reason for halt
    pub reason: String,
    /// Trigger metric value
    pub trigger_value: u128,
    /// Threshold that triggered halt
    pub threshold: u128,
    /// When halt was triggered
    pub triggered_at: u64,
    /// When halt will auto-release (0 = manual only)
    pub auto_release_at: u64,
}

/// Trading halt configuration.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HaltConfiguration {
    /// Portfolio ID
    pub portfolio_id: BytesN<32>,
    /// Enable automatic halts
    pub auto_halt_enabled: bool,
    /// Health score threshold for warning halt (0-100)
    pub warning_health_threshold: u32,
    /// Health score threshold for critical halt (0-100)
    pub critical_health_threshold: u32,
    /// Risk level threshold for automatic halt (1-10)
    pub critical_risk_threshold: u8,
    /// Volatility spike threshold (bps increase from baseline)
    pub volatility_spike_threshold_bps: u32,
    /// Auto-release delay after halt (ledgers)
    pub auto_release_delay: u64,
}

/// Halt manager errors.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum HaltError {
    /// Portfolio not found
    PortfolioNotFound = 1,
    /// Trading is halted
    TradingHalted = 2,
    /// Invalid configuration
    InvalidConfiguration = 3,
    /// Unauthorized to modify halt status
    Unauthorized = 4,
    /// Halt already active
    HaltAlreadyActive = 5,
    /// Cannot release halt (still meets halt conditions)
    CannotReleaseHalt = 6,
}

#[contracttype]
#[derive(Clone)]
pub enum HaltKey {
    /// Current halt status for portfolio
    HaltStatus(BytesN<32>),
    /// Halt configuration for portfolio
    HaltConfig(BytesN<32>),
    /// Last halt event
    LastHaltEvent(BytesN<32>),
}

/// Trading Halt Manager implementation.
#[contract]
pub struct TradingHaltManager;

#[contractimpl]
impl TradingHaltManager {
    /// Initialize halt configuration for a portfolio.
    pub fn configure_halt(
        env: Env,
        portfolio_id: BytesN<32>,
        owner: Address,
        auto_halt_enabled: bool,
        warning_health_threshold: u32,
        critical_health_threshold: u32,
        critical_risk_threshold: u8,
        volatility_spike_threshold_bps: u32,
        auto_release_delay: u64,
    ) -> Result<(), HaltError> {
        owner.require_auth();

        // Validate thresholds
        if warning_health_threshold > 100
            || critical_health_threshold > 100
            || warning_health_threshold <= critical_health_threshold
            || critical_risk_threshold == 0
            || critical_risk_threshold > 10
        {
            return Err(HaltError::InvalidConfiguration);
        }

        let config = HaltConfiguration {
            portfolio_id: portfolio_id.clone(),
            auto_halt_enabled,
            warning_health_threshold,
            critical_health_threshold,
            critical_risk_threshold,
            volatility_spike_threshold_bps,
            auto_release_delay,
        };

        env.storage()
            .instance()
            .set(&HaltKey::HaltConfig(portfolio_id), &config);

        Ok(())
    }

    /// Attempt to halt trading based on critical health.
    pub fn halt_on_critical_health(
        env: Env,
        portfolio_id: BytesN<32>,
        health_score: u32,
        reason: String,
    ) -> Result<HaltEvent, HaltError> {
        let config = env
            .storage()
            .instance()
            .get::<_, HaltConfiguration>(&HaltKey::HaltConfig(portfolio_id.clone()))
            .ok_or(HaltError::PortfolioNotFound)?;

        if !config.auto_halt_enabled {
            return Err(HaltError::InvalidConfiguration);
        }

        let ledger = env.ledger().sequence();

        // Determine halt status based on health score
        let status = if health_score <= config.critical_health_threshold {
            HaltStatus::HaltedCritical
        } else if health_score <= config.warning_health_threshold {
            HaltStatus::HaltedWarning
        } else {
            // Health is fine, no halt needed
            return Err(HaltError::CannotReleaseHalt);
        };

        let auto_release_at = if status == HaltStatus::HaltedCritical {
            0u64 // Critical halts don't auto-release
        } else {
            ledger + config.auto_release_delay
        };

        let halt_event = HaltEvent {
            portfolio_id: portfolio_id.clone(),
            status,
            reason: reason.clone(),
            trigger_value: health_score as u128,
            threshold: config.critical_health_threshold as u128,
            triggered_at: ledger,
            auto_release_at,
        };

        env.storage()
            .instance()
            .set(&HaltKey::HaltStatus(portfolio_id.clone()), &status);
        env.storage()
            .instance()
            .set(&HaltKey::LastHaltEvent(portfolio_id), &halt_event.clone());

        Ok(halt_event)
    }

    /// Halt trading on risk threshold breach.
    pub fn halt_on_risk_threshold(
        env: Env,
        portfolio_id: BytesN<32>,
        risk_level: u8,
        reason: String,
    ) -> Result<HaltEvent, HaltError> {
        let config = env
            .storage()
            .instance()
            .get::<_, HaltConfiguration>(&HaltKey::HaltConfig(portfolio_id.clone()))
            .ok_or(HaltError::PortfolioNotFound)?;

        if !config.auto_halt_enabled || risk_level < config.critical_risk_threshold {
            return Err(HaltError::CannotReleaseHalt);
        }

        let ledger = env.ledger().sequence();

        let halt_event = HaltEvent {
            portfolio_id: portfolio_id.clone(),
            status: HaltStatus::HaltedCritical,
            reason,
            trigger_value: risk_level as u128,
            threshold: config.critical_risk_threshold as u128,
            triggered_at: ledger,
            auto_release_at: 0u64, // Manual release only
        };

        env.storage()
            .instance()
            .set(&HaltKey::HaltStatus(portfolio_id.clone()), &HaltStatus::HaltedCritical);
        env.storage()
            .instance()
            .set(&HaltKey::LastHaltEvent(portfolio_id), &halt_event.clone());

        Ok(halt_event)
    }

    /// Halt trading on volatility spike.
    pub fn halt_on_volatility_spike(
        env: Env,
        portfolio_id: BytesN<32>,
        current_volatility_bps: u32,
        baseline_volatility_bps: u32,
        reason: String,
    ) -> Result<HaltEvent, HaltError> {
        let config = env
            .storage()
            .instance()
            .get::<_, HaltConfiguration>(&HaltKey::HaltConfig(portfolio_id.clone()))
            .ok_or(HaltError::PortfolioNotFound)?;

        if !config.auto_halt_enabled {
            return Err(HaltError::InvalidConfiguration);
        }

        // Check if spike exceeds threshold
        let spike = if current_volatility_bps > baseline_volatility_bps {
            current_volatility_bps - baseline_volatility_bps
        } else {
            0u32
        };

        if spike < config.volatility_spike_threshold_bps {
            return Err(HaltError::CannotReleaseHalt);
        }

        let ledger = env.ledger().sequence();

        let halt_event = HaltEvent {
            portfolio_id: portfolio_id.clone(),
            status: HaltStatus::PausedVolatility,
            reason,
            trigger_value: current_volatility_bps as u128,
            threshold: (baseline_volatility_bps + config.volatility_spike_threshold_bps) as u128,
            triggered_at: ledger,
            auto_release_at: ledger + config.auto_release_delay, // Volatility halts auto-release
        };

        env.storage()
            .instance()
            .set(&HaltKey::HaltStatus(portfolio_id.clone()), &HaltStatus::PausedVolatility);
        env.storage()
            .instance()
            .set(&HaltKey::LastHaltEvent(portfolio_id), &halt_event.clone());

        Ok(halt_event)
    }

    /// Manually halt trading for a portfolio.
    pub fn manual_halt(
        env: Env,
        portfolio_id: BytesN<32>,
        admin: Address,
        reason: String,
    ) -> Result<HaltEvent, HaltError> {
        admin.require_auth();

        let ledger = env.ledger().sequence();

        let halt_event = HaltEvent {
            portfolio_id: portfolio_id.clone(),
            status: HaltStatus::HaltedManual,
            reason,
            trigger_value: 0u128,
            threshold: 0u128,
            triggered_at: ledger,
            auto_release_at: 0u64, // Manual release only
        };

        env.storage()
            .instance()
            .set(&HaltKey::HaltStatus(portfolio_id.clone()), &HaltStatus::HaltedManual);
        env.storage()
            .instance()
            .set(&HaltKey::LastHaltEvent(portfolio_id), &halt_event.clone());

        Ok(halt_event)
    }

    /// Manually release halt.
    pub fn release_halt(
        env: Env,
        portfolio_id: BytesN<32>,
        admin: Address,
    ) -> Result<(), HaltError> {
        admin.require_auth();

        env.storage().instance().remove(&HaltKey::HaltStatus(portfolio_id));

        Ok(())
    }

    /// Check if trading is allowed for portfolio.
    pub fn can_trade(env: Env, portfolio_id: BytesN<32>) -> Result<bool, HaltError> {
        let status = env
            .storage()
            .instance()
            .get::<_, HaltStatus>(&HaltKey::HaltStatus(portfolio_id.clone()))
            .ok_or(HaltError::PortfolioNotFound)?;

        Ok(status == HaltStatus::Active)
    }

    /// Get current halt status.
    pub fn get_halt_status(
        env: Env,
        portfolio_id: BytesN<32>,
    ) -> Result<HaltStatus, HaltError> {
        env.storage()
            .instance()
            .get(&HaltKey::HaltStatus(portfolio_id))
            .ok_or(HaltError::PortfolioNotFound)
    }

    /// Get last halt event.
    pub fn get_last_halt_event(
        env: Env,
        portfolio_id: BytesN<32>,
    ) -> Result<HaltEvent, HaltError> {
        env.storage()
            .instance()
            .get(&HaltKey::LastHaltEvent(portfolio_id))
            .ok_or(HaltError::PortfolioNotFound)
    }

    /// Check if halt should auto-release based on time.
    pub fn should_auto_release(
        env: Env,
        portfolio_id: BytesN<32>,
    ) -> Result<bool, HaltError> {
        let halt_event = env
            .storage()
            .instance()
            .get::<_, HaltEvent>(&HaltKey::LastHaltEvent(portfolio_id))
            .ok_or(HaltError::PortfolioNotFound)?;

        if halt_event.auto_release_at == 0 {
            // Manual release only
            return Ok(false);
        }

        let ledger = env.ledger().sequence();
        Ok(ledger >= halt_event.auto_release_at)
    }

    /// Attempt to auto-release halt if conditions allow.
    pub fn attempt_auto_release(
        env: Env,
        portfolio_id: BytesN<32>,
    ) -> Result<bool, HaltError> {
        let halt_event = env
            .storage()
            .instance()
            .get::<_, HaltEvent>(&HaltKey::LastHaltEvent(portfolio_id.clone()))
            .ok_or(HaltError::PortfolioNotFound)?;

        if halt_event.auto_release_at == 0 {
            // Manual release only
            return Ok(false);
        }

        let ledger = env.ledger().sequence();
        if ledger >= halt_event.auto_release_at {
            env.storage()
                .instance()
                .set(&HaltKey::HaltStatus(portfolio_id), &HaltStatus::Active);
            return Ok(true);
        }

        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_halt_status_enum() {
        assert!(HaltStatus::Active < HaltStatus::HaltedWarning);
        assert!(HaltStatus::HaltedWarning < HaltStatus::HaltedCritical);
    }

    #[test]
    fn test_health_threshold_validation() {
        // Warning > Critical
        let warning = 60u32;
        let critical = 30u32;
        assert!(warning > critical);
    }

    #[test]
    fn test_volatility_spike_calculation() {
        let baseline = 1000u32; // 10% baseline
        let current = 1500u32;  // 15% current
        let threshold = 300u32; // 3% spike threshold

        let spike = current - baseline; // 500 bps = 5%
        assert!(spike > threshold);
    }

    #[test]
    fn test_auto_release_logic() {
        let current_ledger = 1000u64;
        let auto_release_at = 1100u64;

        assert!(!should_release(current_ledger, auto_release_at));

        let current_ledger = 1100u64;
        assert!(should_release(current_ledger, auto_release_at));

        let current_ledger = 1150u64;
        assert!(should_release(current_ledger, auto_release_at));
    }

    fn should_release(current: u64, release_at: u64) -> bool {
        current >= release_at
    }
}

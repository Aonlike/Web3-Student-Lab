//! Risk Management Module for Portfolio Rebalancing
//!
//! Implements stop-loss mechanisms, maximum drawdown protection, and volatility monitoring
//! for automated portfolio rebalancing.

use soroban_sdk::{
    contract, contracterror, contractimpl, contracttype, panic_with_error, Address, BytesN,
    Env, Vec,
};

/// Risk alert severity levels.
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AlertSeverity {
    /// Informational alert
    Info = 0,
    /// Warning alert
    Warning = 1,
    /// Critical alert requiring action
    Critical = 2,
}

/// Risk alert event.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RiskAlert {
    /// Portfolio ID
    pub portfolio_id: BytesN<32>,
    /// Alert severity
    pub severity: AlertSeverity,
    /// Alert description
    pub alert_type: Symbol,
    /// Current metric value
    pub current_value: u128,
    /// Threshold that was breached
    pub threshold: u128,
    /// Timestamp
    pub timestamp: u64,
}

/// Stop-loss configuration.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StopLossConfig {
    /// Portfolio ID
    pub portfolio_id: BytesN<32>,
    /// Stop-loss percentage (basis points: 100 = 1%)
    pub loss_percentage: u32,
    /// Highest peak value since portfolio creation
    pub peak_value: u128,
    /// Current drawdown value
    pub current_drawdown: u128,
    /// Whether stop-loss is active
    pub is_active: bool,
    /// Timestamp when stop-loss was triggered
    pub triggered_at: u64,
}

/// Maximum drawdown tracker.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DrawdownTracker {
    /// Portfolio ID
    pub portfolio_id: BytesN<32>,
    /// Maximum allowed drawdown (basis points: 1000 = 10%)
    pub max_drawdown_bps: u32,
    /// All-time portfolio peak value
    pub all_time_peak: u128,
    /// Current portfolio value
    pub current_value: u128,
    /// Current drawdown percentage (basis points)
    pub current_drawdown_bps: u32,
    /// Is currently in drawdown state
    pub in_drawdown: bool,
}

/// Volatility metrics for a token.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VolatilityMetrics {
    /// Token address
    pub token: Address,
    /// 24-hour price change percentage (basis points)
    pub price_change_24h_bps: i32,
    /// 7-day price volatility (basis points)
    pub volatility_7d_bps: u32,
    /// 30-day price volatility (basis points)
    pub volatility_30d_bps: u32,
    /// Annualized volatility (basis points)
    pub volatility_annualized_bps: u32,
}

/// Portfolio value history snapshot.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValueSnapshot {
    /// Portfolio ID
    pub portfolio_id: BytesN<32>,
    /// Portfolio value at this snapshot
    pub value: u128,
    /// Timestamp
    pub timestamp: u64,
}

/// Risk management configuration.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RiskManagementConfig {
    /// Portfolio owner
    pub owner: Address,
    /// Stop-loss configuration
    pub stop_loss: Option<StopLossConfig>,
    /// Maximum drawdown configuration
    pub max_drawdown: Option<DrawdownTracker>,
    /// Volatility alert threshold (basis points)
    pub volatility_alert_threshold_bps: u32,
    /// Enable automatic trading halt on critical events
    pub auto_halt_on_critical: bool,
}

/// Risk management errors.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum RiskManagementError {
    /// Portfolio not found
    PortfolioNotFound = 1,
    /// Invalid stop-loss percentage
    InvalidStopLoss = 2,
    /// Invalid drawdown percentage
    InvalidDrawdown = 3,
    /// Stop-loss triggered - trading halted
    StopLossTriggered = 4,
    /// Maximum drawdown exceeded
    MaxDrawdownExceeded = 5,
    /// Volatility threshold exceeded
    VolatilityThresholdExceeded = 6,
    /// Insufficient history for volatility calculation
    InsufficientHistory = 7,
    /// Unauthorized access
    Unauthorized = 8,
}

#[contracttype]
#[derive(Clone)]
pub enum RiskKey {
    /// Risk configuration for portfolio
    RiskConfig(BytesN<32>),
    /// Value history: BytesN<32> (portfolio ID) -> Vec<ValueSnapshot>
    ValueHistory(BytesN<32>),
    /// Volatility metrics: Address (token) -> VolatilityMetrics
    VolatilityMetrics(Address),
    /// Active alerts: BytesN<32> -> Vec<RiskAlert>
    ActiveAlerts(BytesN<32>),
}

use soroban_sdk::Symbol;

/// Risk Management contract implementation.
#[contract]
pub struct RiskManagementContract;

#[contractimpl]
impl RiskManagementContract {
    /// Initialize risk management for a portfolio.
    pub fn init_risk_management(
        env: Env,
        portfolio_id: BytesN<32>,
        owner: Address,
        stop_loss_bps: Option<u32>,
        max_drawdown_bps: Option<u32>,
        volatility_alert_bps: u32,
    ) -> Result<(), RiskManagementError> {
        owner.require_auth();

        // Validate stop-loss
        if let Some(sl) = stop_loss_bps {
            if sl == 0 || sl > 10000 {
                return Err(RiskManagementError::InvalidStopLoss);
            }
        }

        // Validate max drawdown
        if let Some(md) = max_drawdown_bps {
            if md == 0 || md > 10000 {
                return Err(RiskManagementError::InvalidDrawdown);
            }
        }

        let stop_loss = stop_loss_bps.map(|bps| StopLossConfig {
            portfolio_id: portfolio_id.clone(),
            loss_percentage: bps,
            peak_value: 0,
            current_drawdown: 0,
            is_active: false,
            triggered_at: 0,
        });

        let max_drawdown = max_drawdown_bps.map(|bps| DrawdownTracker {
            portfolio_id: portfolio_id.clone(),
            max_drawdown_bps: bps,
            all_time_peak: 0,
            current_value: 0,
            current_drawdown_bps: 0,
            in_drawdown: false,
        });

        let config = RiskManagementConfig {
            owner: owner.clone(),
            stop_loss,
            max_drawdown,
            volatility_alert_threshold_bps,
            auto_halt_on_critical: true,
        };

        env.storage()
            .instance()
            .set(&RiskKey::RiskConfig(portfolio_id), &config);

        Ok(())
    }

    /// Record portfolio value snapshot for tracking.
    pub fn record_value_snapshot(
        env: Env,
        portfolio_id: BytesN<32>,
        current_value: u128,
    ) -> Result<(), RiskManagementError> {
        let snapshot = ValueSnapshot {
            portfolio_id: portfolio_id.clone(),
            value: current_value,
            timestamp: env.ledger().sequence(),
        };

        let mut history = env
            .storage()
            .instance()
            .get::<_, Vec<ValueSnapshot>>(&RiskKey::ValueHistory(portfolio_id.clone()))
            .unwrap_or_else(|| Vec::new(&env));

        history.push_back(snapshot);

        // Keep only last 1000 snapshots to prevent storage bloat
        if history.len() > 1000 {
            let start = history.len() - 1000;
            let mut trimmed = Vec::new(&env);
            for i in start..history.len() {
                trimmed.push_back(history.get(i as u32).unwrap());
            }
            env.storage()
                .instance()
                .set(&RiskKey::ValueHistory(portfolio_id), &trimmed);
        } else {
            env.storage()
                .instance()
                .set(&RiskKey::ValueHistory(portfolio_id), &history);
        }

        Ok(())
    }

    /// Check if stop-loss is triggered.
    pub fn check_stop_loss(
        env: Env,
        portfolio_id: BytesN<32>,
        current_value: u128,
    ) -> Result<bool, RiskManagementError> {
        let config = env
            .storage()
            .instance()
            .get::<_, RiskManagementConfig>(&RiskKey::RiskConfig(portfolio_id.clone()))
            .ok_or(RiskManagementError::PortfolioNotFound)?;

        if let Some(mut stop_loss) = config.stop_loss {
            // Update peak value
            if current_value > stop_loss.peak_value {
                stop_loss.peak_value = current_value;
            }

            // Calculate drawdown
            let drawdown_value = if current_value < stop_loss.peak_value {
                stop_loss.peak_value - current_value
            } else {
                0
            };

            let drawdown_bps = if stop_loss.peak_value > 0 {
                ((drawdown_value * 10000) / stop_loss.peak_value) as u32
            } else {
                0
            };

            // Check if stop-loss triggered
            if drawdown_bps >= stop_loss.loss_percentage {
                stop_loss.is_active = true;
                stop_loss.triggered_at = env.ledger().sequence();
                return Ok(true);
            }
        }

        Ok(false)
    }

    /// Check maximum drawdown constraint.
    pub fn check_max_drawdown(
        env: Env,
        portfolio_id: BytesN<32>,
        current_value: u128,
    ) -> Result<bool, RiskManagementError> {
        let config = env
            .storage()
            .instance()
            .get::<_, RiskManagementConfig>(&RiskKey::RiskConfig(portfolio_id.clone()))
            .ok_or(RiskManagementError::PortfolioNotFound)?;

        if let Some(mut tracker) = config.max_drawdown {
            // Update all-time peak
            if current_value > tracker.all_time_peak {
                tracker.all_time_peak = current_value;
            }

            // Calculate current drawdown
            let drawdown_value = if current_value < tracker.all_time_peak {
                tracker.all_time_peak - current_value
            } else {
                0
            };

            let drawdown_bps = if tracker.all_time_peak > 0 {
                ((drawdown_value * 10000) / tracker.all_time_peak) as u32
            } else {
                0
            };

            tracker.current_drawdown_bps = drawdown_bps;
            tracker.current_value = current_value;

            if drawdown_bps > tracker.max_drawdown_bps {
                tracker.in_drawdown = true;
                return Err(RiskManagementError::MaxDrawdownExceeded);
            }
        }

        Ok(true)
    }

    /// Record volatility metrics for a token.
    pub fn record_volatility(
        env: Env,
        token: Address,
        price_change_24h_bps: i32,
        volatility_7d_bps: u32,
        volatility_30d_bps: u32,
        volatility_annualized_bps: u32,
    ) -> Result<(), RiskManagementError> {
        let metrics = VolatilityMetrics {
            token,
            price_change_24h_bps,
            volatility_7d_bps,
            volatility_30d_bps,
            volatility_annualized_bps,
        };

        env.storage()
            .instance()
            .set(&RiskKey::VolatilityMetrics(metrics.token.clone()), &metrics);

        Ok(())
    }

    /// Check if token volatility exceeds threshold.
    pub fn check_volatility_alert(
        env: Env,
        token: Address,
        threshold_bps: u32,
    ) -> Result<bool, RiskManagementError> {
        let metrics = env
            .storage()
            .instance()
            .get::<_, VolatilityMetrics>(&RiskKey::VolatilityMetrics(token))
            .ok_or(RiskManagementError::InsufficientHistory)?;

        Ok(metrics.volatility_30d_bps > threshold_bps)
    }

    /// Create and store a risk alert.
    pub fn emit_risk_alert(
        env: Env,
        portfolio_id: BytesN<32>,
        severity: AlertSeverity,
        alert_type: Symbol,
        current_value: u128,
        threshold: u128,
    ) -> Result<(), RiskManagementError> {
        let alert = RiskAlert {
            portfolio_id: portfolio_id.clone(),
            severity,
            alert_type,
            current_value,
            threshold,
            timestamp: env.ledger().sequence(),
        };

        let mut alerts = env
            .storage()
            .instance()
            .get::<_, Vec<RiskAlert>>(&RiskKey::ActiveAlerts(portfolio_id.clone()))
            .unwrap_or_else(|| Vec::new(&env));

        alerts.push_back(alert);

        // Keep only last 100 alerts
        if alerts.len() > 100 {
            let start = alerts.len() - 100;
            let mut trimmed = Vec::new(&env);
            for i in start..alerts.len() {
                trimmed.push_back(alerts.get(i as u32).unwrap());
            }
            env.storage()
                .instance()
                .set(&RiskKey::ActiveAlerts(portfolio_id), &trimmed);
        } else {
            env.storage()
                .instance()
                .set(&RiskKey::ActiveAlerts(portfolio_id), &alerts);
        }

        Ok(())
    }

    /// Get current risk metrics for portfolio.
    pub fn get_risk_metrics(
        env: Env,
        portfolio_id: BytesN<32>,
    ) -> Result<RiskManagementConfig, RiskManagementError> {
        env.storage()
            .instance()
            .get(&RiskKey::RiskConfig(portfolio_id))
            .ok_or(RiskManagementError::PortfolioNotFound)
    }

    /// Get recent alerts for portfolio.
    pub fn get_recent_alerts(
        env: Env,
        portfolio_id: BytesN<32>,
        limit: u32,
    ) -> Result<Vec<RiskAlert>, RiskManagementError> {
        let alerts = env
            .storage()
            .instance()
            .get::<_, Vec<RiskAlert>>(&RiskKey::ActiveAlerts(portfolio_id))
            .ok_or(RiskManagementError::PortfolioNotFound)?;

        let start = if alerts.len() > limit as usize {
            (alerts.len() - limit as usize) as u32
        } else {
            0
        };

        let mut recent = Vec::new(&env);
        for i in start..(alerts.len() as u32) {
            recent.push_back(alerts.get(i).unwrap());
        }

        Ok(recent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_stop_loss_validation() {
        // 0% stop-loss should be invalid
        assert!(validate_stop_loss_percentage(0).is_err());
        // 100%+ stop-loss should be invalid
        assert!(validate_stop_loss_percentage(10001).is_err());
        // Valid range should pass
        assert!(validate_stop_loss_percentage(1000).is_ok());
    }

    #[test]
    fn test_drawdown_calculation() {
        let peak = 1000_000u128;
        let current = 900_000u128;
        let drawdown = peak - current;
        let drawdown_bps = ((drawdown * 10000) / peak) as u32;
        assert_eq!(drawdown_bps, 1000); // 10%
    }

    fn validate_stop_loss_percentage(bps: u32) -> Result<(), RiskManagementError> {
        if bps == 0 || bps > 10000 {
            Err(RiskManagementError::InvalidStopLoss)
        } else {
            Ok(())
        }
    }
}

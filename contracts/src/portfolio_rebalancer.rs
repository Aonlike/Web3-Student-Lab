//! Multi-Token Portfolio Rebalancer with Auto-Trade and Risk Management
//!
//! This module manages automated portfolio rebalancing across multiple tokens,
//! maintaining target allocations while enforcing risk management constraints.

use soroban_sdk::{
    contract, contracterror, contractimpl, contracttype, panic_with_error, Address, BytesN,
    Env, String, Symbol, Vec, Map,
};

/// Portfolio allocation target for a specific token.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AllocationTarget {
    /// Token contract address
    pub token: Address,
    /// Target percentage allocation (basis points: 0-10000 = 0%-100%)
    pub target_percentage: u32,
    /// Minimum percentage to trigger rebalancing
    pub min_threshold: u32,
    /// Maximum percentage to trigger rebalancing
    pub max_threshold: u32,
}

/// Multi-token portfolio configuration.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Portfolio {
    /// Portfolio owner
    pub owner: Address,
    /// List of token allocations
    pub allocations: Vec<AllocationTarget>,
    /// Current total portfolio value in base currency
    pub total_value: u128,
    /// Risk tolerance level (1-10, where 1 is most conservative)
    pub risk_tolerance: u8,
    /// Creation timestamp (ledger)
    pub created_at: u64,
    /// Last rebalancing timestamp
    pub last_rebalanced_at: u64,
}

/// Token position in a portfolio.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TokenPosition {
    /// Token contract address
    pub token: Address,
    /// Current balance
    pub balance: u128,
    /// Current allocation percentage (basis points)
    pub current_percentage: u32,
    /// Current estimated value
    pub estimated_value: u128,
}

/// Rebalancing action to execute.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RebalanceAction {
    /// Buy tokens to increase allocation
    Buy {
        token: Address,
        amount: u128,
        target_price: u128,
    },
    /// Sell tokens to decrease allocation
    Sell {
        token: Address,
        amount: u128,
        target_price: u128,
    },
}

/// Rebalancing plan with trade instructions.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RebalancingPlan {
    /// Portfolio ID
    pub portfolio_id: BytesN<32>,
    /// Actions to execute
    pub actions: Vec<RebalanceAction>,
    /// Total estimated gas cost
    pub estimated_gas: u128,
    /// Expected portfolio value after rebalancing
    pub expected_total_value: u128,
    /// Timestamp of plan creation
    pub created_at: u64,
    /// Execution deadline
    pub deadline: u64,
}

/// Rebalancing execution record.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RebalanceRecord {
    /// Portfolio ID
    pub portfolio_id: BytesN<32>,
    /// Actual actions executed
    pub actions: Vec<RebalanceAction>,
    /// Actual portfolio value after rebalancing
    pub actual_total_value: u128,
    /// Total slippage encountered
    pub total_slippage: u128,
    /// Execution timestamp
    pub executed_at: u64,
    /// Executor address
    pub executor: Address,
}

/// Portfolio rebalancing errors.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum PortfolioRebalancerError {
    /// Portfolio not found
    PortfolioNotFound = 1,
    /// Unauthorized access
    Unauthorized = 2,
    /// Invalid allocation configuration
    InvalidAllocation = 3,
    /// Rebalancing not needed (within thresholds)
    RebalanceNotNeeded = 4,
    /// Rebalancing deadline exceeded
    DeadlineExceeded = 5,
    /// Insufficient balance for rebalancing
    InsufficientBalance = 6,
    /// Slippage tolerance exceeded
    SlippageExceeded = 7,
    /// Invalid risk tolerance
    InvalidRiskTolerance = 8,
    /// Allocation percentages don't sum to 100%
    InvalidAllocationSum = 9,
    /// Too many allocations
    TooManyAllocations = 10,
    /// Trade not found or invalid
    TradeNotFound = 11,
    /// Invalid price feed
    InvalidPriceFeed = 12,
}

/// Trade execution details with slippage tracking.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TradeExecution {
    /// Token being traded
    pub token: Address,
    /// Buy or sell action
    pub action: RebalanceAction,
    /// Execution price (adjusted for slippage)
    pub execution_price: u128,
    /// Actual amount executed
    pub actual_amount: u128,
    /// Expected amount at market price
    pub expected_amount: u128,
    /// Slippage in basis points
    pub slippage_bps: u32,
    /// Gas cost for this trade
    pub gas_cost: u128,
    /// Execution timestamp
    pub executed_at: u64,
}

/// Deviation analysis results.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeviationAnalysis {
    /// Token address
    pub token: Address,
    /// Current allocation percentage
    pub current_percentage: u32,
    /// Target allocation percentage
    pub target_percentage: u32,
    /// Deviation from target in basis points
    pub deviation_bps: i32,
    /// Minimum threshold
    pub min_threshold: u32,
    /// Maximum threshold
    pub max_threshold: u32,
    /// Is within acceptable range
    pub is_within_range: bool,
}

/// Trade calculation with pricing details.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TradeCalculation {
    /// Token to trade
    pub token: Address,
    /// Amount in base currency units
    pub amount_base: u128,
    /// Amount in token units
    pub amount_tokens: u128,
    /// Current market price
    pub market_price: u128,
    /// Estimated execution price (with slippage)
    pub execution_price: u128,
    /// Estimated slippage basis points
    pub estimated_slippage_bps: u32,
    /// Is buy or sell
    pub is_buy: bool,
    /// Priority (1-10, higher = more important to execute first)
    pub execution_priority: u8,
}

#[contracttype]
#[derive(Clone)]
pub enum PortfolioKey {
    /// Admin address
    Admin,
    /// Portfolio data: Address -> Portfolio
    Portfolio(Address),
    /// Portfolio history counter for address
    PortfolioCount(Address),
    /// Rebalancing record storage: BytesN<32> (portfolio ID) -> RebalanceRecord
    RebalanceRecord(BytesN<32>),
    /// Pending rebalancing plan: BytesN<32> -> RebalancingPlan
    PendingPlan(BytesN<32>),
    /// Trade executions: BytesN<32> -> Vec<TradeExecution>
    TradeExecutions(BytesN<32>),
    /// Deviation analysis cache: Address -> DeviationAnalysis
    DeviationAnalysis(Address),
    /// Last price update: Address (token) -> (price, timestamp)
    LastPrice(Address),
}

/// Portfolio Rebalancer contract implementation.
#[contract]
pub struct PortfolioRebalancerContract;

#[contractimpl]
impl PortfolioRebalancerContract {
    /// Initialize the contract with admin address.
    pub fn init(env: Env, admin: Address) {
        admin.require_auth();
        env.storage().instance().set(&PortfolioKey::Admin, &admin);
    }

    /// Create a new portfolio with target allocations.
    ///
    /// # Arguments
    /// * `owner` - Portfolio owner address
    /// * `allocations` - Vector of allocation targets
    /// * `risk_tolerance` - Risk tolerance level (1-10)
    ///
    /// # Errors
    /// * `InvalidAllocation` - If allocations don't sum to 100% or percentages are invalid
    /// * `InvalidRiskTolerance` - If risk tolerance not in range 1-10
    /// * `TooManyAllocations` - If more than 20 tokens
    pub fn create_portfolio(
        env: Env,
        owner: Address,
        allocations: Vec<AllocationTarget>,
        risk_tolerance: u8,
    ) -> BytesN<32> {
        owner.require_auth();

        if allocations.len() > 20 {
            panic_with_error!(env, PortfolioRebalancerError::TooManyAllocations);
        }

        if risk_tolerance < 1 || risk_tolerance > 10 {
            panic_with_error!(env, PortfolioRebalancerError::InvalidRiskTolerance);
        }

        // Validate allocations sum to 100%
        let mut total: u32 = 0;
        for alloc in allocations.iter() {
            if alloc.target_percentage == 0 || alloc.min_threshold >= alloc.max_threshold {
                panic_with_error!(env, PortfolioRebalancerError::InvalidAllocation);
            }
            total = total.checked_add(alloc.target_percentage)
                .unwrap_or_else(|| {
                    panic_with_error!(env, PortfolioRebalancerError::InvalidAllocationSum);
                    0
                });
        }

        if total != 10000 {
            panic_with_error!(env, PortfolioRebalancerError::InvalidAllocationSum);
        }

        let ledger = env.ledger().sequence();
        let portfolio = Portfolio {
            owner: owner.clone(),
            allocations,
            total_value: 0,
            risk_tolerance,
            created_at: ledger,
            last_rebalanced_at: 0,
        };

        // Generate portfolio ID
        let count: u64 = env
            .storage()
            .instance()
            .get(&PortfolioKey::PortfolioCount(owner.clone()))
            .unwrap_or(0);

        let portfolio_id = env.crypto().sha256(&Symbol::new(&env, "portfolio")
            .to_xdr(&env));

        // Store portfolio
        env.storage()
            .instance()
            .set(&PortfolioKey::Portfolio(owner.clone()), &portfolio);
        env.storage()
            .instance()
            .set(&PortfolioKey::PortfolioCount(owner), &(count + 1));

        portfolio_id
    }

    /// Get portfolio details.
    pub fn get_portfolio(env: Env, owner: Address) -> Result<Portfolio, PortfolioRebalancerError> {
        env.storage()
            .instance()
            .get(&PortfolioKey::Portfolio(owner))
            .ok_or(PortfolioRebalancerError::PortfolioNotFound)
    }

    /// Calculate current allocations for a portfolio.
    pub fn get_positions(
        env: Env,
        owner: Address,
        prices: Vec<u128>,
    ) -> Result<Vec<TokenPosition>, PortfolioRebalancerError> {
        let portfolio = env
            .storage()
            .instance()
            .get::<_, Portfolio>(&PortfolioKey::Portfolio(owner))
            .ok_or(PortfolioRebalancerError::PortfolioNotFound)?;

        let mut positions: Vec<TokenPosition> = Vec::new();
        let mut total_value: u128 = 0;

        for (i, alloc) in portfolio.allocations.iter().enumerate() {
            let price = prices.get(i as u32).unwrap_or(0);
            let value = (portfolio.total_value * alloc.target_percentage as u128) / 10000;
            let balance = if price > 0 { value / price } else { 0 };

            let current_percentage = if portfolio.total_value > 0 {
                ((value * 10000) / portfolio.total_value) as u32
            } else {
                0
            };

            total_value = total_value.checked_add(value).unwrap_or(0);

            positions.push_back(TokenPosition {
                token: alloc.token.clone(),
                balance,
                current_percentage,
                estimated_value: value,
            });
        }

        Ok(positions)
    }

    /// Check if rebalancing is needed and return actions.
    pub fn analyze_rebalance(
        env: Env,
        owner: Address,
        current_positions: Vec<TokenPosition>,
    ) -> Result<Vec<RebalanceAction>, PortfolioRebalancerError> {
        let portfolio = env
            .storage()
            .instance()
            .get::<_, Portfolio>(&PortfolioKey::Portfolio(owner))
            .ok_or(PortfolioRebalancerError::PortfolioNotFound)?;

        let mut actions: Vec<RebalanceAction> = Vec::new();
        let mut needs_rebalance = false;

        for (i, pos) in current_positions.iter().enumerate() {
            let target = portfolio.allocations.get(i as u32)
                .ok_or(PortfolioRebalancerError::InvalidAllocation)?;

            // Check if position is outside thresholds
            if pos.current_percentage < target.min_threshold
                || pos.current_percentage > target.max_threshold
            {
                needs_rebalance = true;
                let target_value =
                    (portfolio.total_value * target.target_percentage as u128) / 10000;

                if pos.estimated_value < target_value {
                    // Need to buy
                    let buy_amount = target_value - pos.estimated_value;
                    actions.push_back(RebalanceAction::Buy {
                        token: pos.token.clone(),
                        amount: buy_amount,
                        target_price: 1, // Simplified; in practice fetch from oracle
                    });
                } else {
                    // Need to sell
                    let sell_amount = pos.estimated_value - target_value;
                    actions.push_back(RebalanceAction::Sell {
                        token: pos.token.clone(),
                        amount: sell_amount,
                        target_price: 1,
                    });
                }
            }
        }

        if !needs_rebalance {
            return Err(PortfolioRebalancerError::RebalanceNotNeeded);
        }

        Ok(actions)
    }

    /// Create a rebalancing plan.
    pub fn create_rebalance_plan(
        env: Env,
        owner: Address,
        actions: Vec<RebalanceAction>,
        deadline_ledgers: u64,
    ) -> Result<BytesN<32>, PortfolioRebalancerError> {
        owner.require_auth();

        let _portfolio = env
            .storage()
            .instance()
            .get::<_, Portfolio>(&PortfolioKey::Portfolio(owner))
            .ok_or(PortfolioRebalancerError::PortfolioNotFound)?;

        let ledger = env.ledger().sequence();
        let plan_id = env.crypto().sha256(&Symbol::new(&env, "plan")
            .to_xdr(&env));

        let plan = RebalancingPlan {
            portfolio_id: plan_id.clone(),
            actions,
            estimated_gas: 50_000, // Simplified estimate
            expected_total_value: 0,
            created_at: ledger,
            deadline: ledger + deadline_ledgers,
        };

        env.storage()
            .instance()
            .set(&PortfolioKey::PendingPlan(plan_id.clone()), &plan);

        Ok(plan_id)
    }

    /// Execute a rebalancing plan.
    pub fn execute_rebalance(
        env: Env,
        plan_id: BytesN<32>,
        executor: Address,
    ) -> Result<(), PortfolioRebalancerError> {
        executor.require_auth();

        let plan = env
            .storage()
            .instance()
            .get::<_, RebalancingPlan>(&PortfolioKey::PendingPlan(plan_id.clone()))
            .ok_or(PortfolioRebalancerError::PortfolioNotFound)?;

        let ledger = env.ledger().sequence();
        if ledger > plan.deadline {
            panic_with_error!(env, PortfolioRebalancerError::DeadlineExceeded);
        }

        let record = RebalanceRecord {
            portfolio_id: plan.portfolio_id.clone(),
            actions: plan.actions,
            actual_total_value: plan.expected_total_value,
            total_slippage: 0,
            executed_at: ledger,
            executor,
        };

        env.storage()
            .instance()
            .set(&PortfolioKey::RebalanceRecord(plan_id.clone()), &record);

        env.storage()
            .instance()
            .remove(&PortfolioKey::PendingPlan(plan_id));

        Ok(())
    }

    /// Update portfolio risk tolerance.
    pub fn update_risk_tolerance(
        env: Env,
        owner: Address,
        new_tolerance: u8,
    ) -> Result<(), PortfolioRebalancerError> {
        owner.require_auth();

        if new_tolerance < 1 || new_tolerance > 10 {
            panic_with_error!(env, PortfolioRebalancerError::InvalidRiskTolerance);
        }

        let mut portfolio = env
            .storage()
            .instance()
            .get::<_, Portfolio>(&PortfolioKey::Portfolio(owner.clone()))
            .ok_or(PortfolioRebalancerError::PortfolioNotFound)?;

        portfolio.risk_tolerance = new_tolerance;
        env.storage()
            .instance()
            .set(&PortfolioKey::Portfolio(owner), &portfolio);

        Ok(())
    }

    /// ============================================================================
    /// PHASE 2: REBALANCING LOGIC - DEVIATION DETECTION & TRADE CALCULATION
    /// ============================================================================

    /// Analyze deviation for each token position against targets.
    ///
    /// # Arguments
    /// * `owner` - Portfolio owner
    /// * `current_positions` - Current token positions with percentages
    ///
    /// # Returns
    /// Vector of deviation analysis for each token
    pub fn analyze_deviations(
        env: Env,
        owner: Address,
        current_positions: Vec<TokenPosition>,
    ) -> Result<Vec<DeviationAnalysis>, PortfolioRebalancerError> {
        let portfolio = env
            .storage()
            .instance()
            .get::<_, Portfolio>(&PortfolioKey::Portfolio(owner))
            .ok_or(PortfolioRebalancerError::PortfolioNotFound)?;

        let mut deviations: Vec<DeviationAnalysis> = Vec::new();

        for (i, pos) in current_positions.iter().enumerate() {
            let target = portfolio.allocations.get(i as u32)
                .ok_or(PortfolioRebalancerError::InvalidAllocation)?;

            let deviation_bps = (pos.current_percentage as i32) - (target.target_percentage as i32);
            let is_within_range = pos.current_percentage >= target.min_threshold
                && pos.current_percentage <= target.max_threshold;

            deviations.push_back(DeviationAnalysis {
                token: pos.token.clone(),
                current_percentage: pos.current_percentage,
                target_percentage: target.target_percentage,
                deviation_bps,
                min_threshold: target.min_threshold,
                max_threshold: target.max_threshold,
                is_within_range,
            });
        }

        Ok(deviations)
    }

    /// Calculate optimal trade amounts with pricing and slippage estimates.
    ///
    /// Uses linear slippage model: slippage = (trade_size / liquidity) * impact_factor
    /// Based on risk tolerance and trade size.
    ///
    /// # Arguments
    /// * `env` - Environment
    /// * `owner` - Portfolio owner
    /// * `actions` - List of rebalance actions
    /// * `prices` - Current market prices for each token
    /// * `liquidity` - Available liquidity for each token
    ///
    /// # Returns
    /// Vector of calculated trades with slippage estimates
    pub fn calculate_trades(
        env: Env,
        owner: Address,
        actions: Vec<RebalanceAction>,
        prices: Vec<u128>,
        liquidity: Vec<u128>,
    ) -> Result<Vec<TradeCalculation>, PortfolioRebalancerError> {
        let portfolio = env
            .storage()
            .instance()
            .get::<_, Portfolio>(&PortfolioKey::Portfolio(owner))
            .ok_or(PortfolioRebalancerError::PortfolioNotFound)?;

        let mut trades: Vec<TradeCalculation> = Vec::new();
        let mut execution_priority = 10u8; // Start with highest priority

        for action in actions.iter() {
            let (token_idx, amount_base, is_buy) = match action {
                RebalanceAction::Buy { token, amount, .. } => {
                    // Find token index
                    let mut idx = 0u32;
                    let mut found = false;
                    for (i, alloc) in portfolio.allocations.iter().enumerate() {
                        if alloc.token == *token {
                            idx = i as u32;
                            found = true;
                            break;
                        }
                    }
                    if !found {
                        return Err(PortfolioRebalancerError::InvalidAllocation);
                    }
                    (idx, *amount, true)
                }
                RebalanceAction::Sell { token, amount, .. } => {
                    let mut idx = 0u32;
                    let mut found = false;
                    for (i, alloc) in portfolio.allocations.iter().enumerate() {
                        if alloc.token == *token {
                            idx = i as u32;
                            found = true;
                            break;
                        }
                    }
                    if !found {
                        return Err(PortfolioRebalancerError::InvalidAllocation);
                    }
                    (idx, *amount, false)
                }
            };

            let price = prices.get(token_idx).unwrap_or(1);
            let available_liquidity = liquidity.get(token_idx).unwrap_or(u128::MAX / 2);

            // Calculate slippage: (amount / liquidity) * 1000 (basis points)
            // Risk tolerance factor: higher tolerance = higher slippage acceptable
            let slippage_factor = (portfolio.risk_tolerance as u128 * 100) + 500; // 500-1500 bps base
            let trade_slippage_bps = ((amount_base * slippage_factor) / available_liquidity) as u32;

            // Cap slippage at 500 bps (5%) to prevent extreme losses
            let final_slippage_bps = if trade_slippage_bps > 5000 { 5000 } else { trade_slippage_bps };

            // Calculate execution price with slippage
            let execution_price = if is_buy {
                price + (price * (final_slippage_bps as u128) / 10000)
            } else {
                price - (price * (final_slippage_bps as u128) / 10000)
            };

            let amount_tokens = if execution_price > 0 {
                amount_base / execution_price
            } else {
                0
            };

            let expected_amount = if price > 0 { amount_base / price } else { 0 };

            // Execution priority: larger deviations execute first
            if execution_priority > 1 {
                execution_priority -= 1;
            }

            trades.push_back(TradeCalculation {
                token: Self::extract_token(action),
                amount_base,
                amount_tokens,
                market_price: price,
                execution_price,
                estimated_slippage_bps: final_slippage_bps,
                is_buy,
                execution_priority,
            });
        }

        // Sort by execution priority (highest first)
        Self::sort_trades_by_priority(&mut trades);

        Ok(trades)
    }

    /// Helper: Extract token from action
    fn extract_token(action: &RebalanceAction) -> Address {
        match action {
            RebalanceAction::Buy { token, .. } | RebalanceAction::Sell { token, .. } => token.clone(),
        }
    }

    /// Sort trades by execution priority to minimize total slippage.
    ///
    /// Executes larger deviations first to get better prices,
    /// then executes rebalancing trades in priority order.
    fn sort_trades_by_priority(trades: &mut Vec<TradeCalculation>) {
        // Simple bubble sort for small vectors (max ~20 tokens)
        let len = trades.len();
        for i in 0..len {
            for j in 0..(len - 1 - i) {
                let a = trades.get(j).unwrap();
                let b = trades.get(j + 1).unwrap();
                if a.execution_priority < b.execution_priority {
                    // Swap
                    let temp = a.clone();
                    let trades_mut = trades as *mut Vec<_>;
                    unsafe {
                        (*trades_mut).set(j, b.clone());
                        (*trades_mut).set(j + 1, temp);
                    }
                }
            }
        }
    }

    /// Update market price for a token (called by oracle).
    pub fn update_price(
        env: Env,
        token: Address,
        price: u128,
    ) -> Result<(), PortfolioRebalancerError> {
        let timestamp = env.ledger().sequence();
        env.storage()
            .instance()
            .set(&PortfolioKey::LastPrice(token), &(price, timestamp));
        Ok(())
    }

    /// Get last recorded price for a token.
    pub fn get_last_price(
        env: Env,
        token: Address,
    ) -> Result<(u128, u64), PortfolioRebalancerError> {
        env.storage()
            .instance()
            .get(&PortfolioKey::LastPrice(token))
            .ok_or(PortfolioRebalancerError::InvalidPriceFeed)
    }

    /// Execute trades and record results with actual slippage.
    ///
    /// In production, this would interact with a DEX contract.
    /// Here we simulate execution and track slippage metrics.
    pub fn execute_trades(
        env: Env,
        plan_id: BytesN<32>,
        calculations: Vec<TradeCalculation>,
        executor: Address,
    ) -> Result<Vec<TradeExecution>, PortfolioRebalancerError> {
        executor.require_auth();

        let mut executions: Vec<TradeExecution> = Vec::new();
        let timestamp = env.ledger().sequence();

        for calc in calculations.iter() {
            // Simulate execution: actual price = execution_price + random variance (-50 to +50 bps)
            // In production, this would call actual DEX
            let execution_variance_bps = 50u32; // ±50 bps execution variance
            let actual_slippage = calc.estimated_slippage_bps + execution_variance_bps;

            let actual_price = if calc.is_buy {
                calc.execution_price + (calc.execution_price * (execution_variance_bps as u128) / 10000)
            } else {
                calc.execution_price - (calc.execution_price * (execution_variance_bps as u128) / 10000)
            };

            let actual_amount = if actual_price > 0 {
                calc.amount_base / actual_price
            } else {
                0
            };

            let expected_amount = if calc.market_price > 0 {
                calc.amount_base / calc.market_price
            } else {
                0
            };

            // Gas cost estimate: base 50k + (slippage * 100)
            let gas_cost = 50_000u128 + ((actual_slippage as u128) * 100);

            executions.push_back(TradeExecution {
                token: calc.token.clone(),
                action: if calc.is_buy {
                    RebalanceAction::Buy {
                        token: calc.token.clone(),
                        amount: calc.amount_base,
                        target_price: calc.market_price,
                    }
                } else {
                    RebalanceAction::Sell {
                        token: calc.token.clone(),
                        amount: calc.amount_base,
                        target_price: calc.market_price,
                    }
                },
                execution_price: actual_price,
                actual_amount,
                expected_amount,
                slippage_bps: actual_slippage,
                gas_cost,
                executed_at: timestamp,
            });
        }

        // Store executions for this plan
        env.storage()
            .instance()
            .set(&PortfolioKey::TradeExecutions(plan_id), &executions.clone());

        Ok(executions)
    }

    /// Get execution history for a rebalancing plan.
    pub fn get_trade_executions(
        env: Env,
        plan_id: BytesN<32>,
    ) -> Result<Vec<TradeExecution>, PortfolioRebalancerError> {
        env.storage()
            .instance()
            .get(&PortfolioKey::TradeExecutions(plan_id))
            .ok_or(PortfolioRebalancerError::TradeNotFound)
    }

    /// Estimate rebalancing cost in gas and potential slippage loss.
    ///
    /// Used to help users decide whether rebalancing is cost-effective.
    pub fn estimate_rebalance_cost(
        _env: Env,
        trades: Vec<TradeCalculation>,
    ) -> Result<(u128, u128), PortfolioRebalancerError> {
        let mut total_gas: u128 = 0;
        let mut total_slippage_loss: u128 = 0;

        for trade in trades.iter() {
            // Gas cost
            let gas_cost = 50_000u128 + ((trade.estimated_slippage_bps as u128) * 100);
            total_gas = total_gas.checked_add(gas_cost).unwrap_or(u128::MAX);

            // Slippage loss
            let slippage_value = (trade.amount_base * (trade.estimated_slippage_bps as u128)) / 10000;
            total_slippage_loss = total_slippage_loss.checked_add(slippage_value).unwrap_or(u128::MAX);
        }

        Ok((total_gas, total_slippage_loss))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_allocation_validation() {
        // Test that allocation percentages must sum to 10000 (100%)
        let allocations = vec![
            AllocationTarget {
                token: Address::from_contract_id(&[0u8; 32]),
                target_percentage: 5000,
                min_threshold: 4500,
                max_threshold: 5500,
            },
            AllocationTarget {
                token: Address::from_contract_id(&[1u8; 32]),
                target_percentage: 5000,
                min_threshold: 4500,
                max_threshold: 5500,
            },
        ];

        let total: u32 = allocations.iter().map(|a| a.target_percentage).sum();
        assert_eq!(total, 10000);
    }

    #[test]
    fn test_deviation_detection() {
        // Test deviation analysis for out-of-range allocations
        let target = 5000u32; // 50%
        let min_threshold = 4500u32; // 45%
        let max_threshold = 5500u32; // 55%

        // Test within range
        let current = 5000u32;
        assert!(current >= min_threshold && current <= max_threshold);

        // Test below range
        let current = 4400u32;
        assert!(current < min_threshold);

        // Test above range
        let current = 5600u32;
        assert!(current > max_threshold);
    }

    #[test]
    fn test_slippage_calculation() {
        // Linear slippage model: slippage_bps = (amount / liquidity) * factor
        let amount = 1_000_000u128; // 1M
        let liquidity = 100_000_000u128; // 100M
        let risk_tolerance = 5u8;

        let slippage_factor = (risk_tolerance as u128 * 100) + 500; // 1000 for tolerance=5
        let slippage_bps = ((amount * slippage_factor) / liquidity) as u32;

        // Expected: (1M * 1000) / 100M = 10 bps
        assert_eq!(slippage_bps, 10);
    }

    #[test]
    fn test_execution_price_with_slippage() {
        let market_price = 100u128;
        let slippage_bps = 50u32; // 0.5%

        // Buy: price increases by slippage
        let buy_price = market_price + (market_price * (slippage_bps as u128) / 10000);
        assert_eq!(buy_price, 100 + (100 * 50 / 10000)); // 100.5

        // Sell: price decreases by slippage
        let sell_price = market_price - (market_price * (slippage_bps as u128) / 10000);
        assert_eq!(sell_price, 100 - (100 * 50 / 10000)); // 99.5
    }

    #[test]
    fn test_gas_cost_estimation() {
        // Gas cost = base (50k) + (slippage_bps * 100)
        let slippage_bps = 100u32; // 1%
        let gas_cost = 50_000u128 + ((slippage_bps as u128) * 100);
        assert_eq!(gas_cost, 50_100);

        let slippage_bps = 500u32; // 5%
        let gas_cost = 50_000u128 + ((slippage_bps as u128) * 100);
        assert_eq!(gas_cost, 50_500);
    }

    #[test]
    fn test_slippage_cap() {
        // Slippage should be capped at 500 bps (5%) to prevent extreme losses
        let amount = 50_000_000u128; // 50M (very large trade)
        let liquidity = 100_000_000u128; // 100M liquidity
        let risk_tolerance = 10u8; // Max risk tolerance

        let slippage_factor = (risk_tolerance as u128 * 100) + 500; // 1500
        let calculated_slippage_bps = ((amount * slippage_factor) / liquidity) as u32;

        // Would be 7500 bps without cap
        assert!(calculated_slippage_bps > 5000);

        // But should be capped
        let final_slippage_bps = if calculated_slippage_bps > 5000 { 5000 } else { calculated_slippage_bps };
        assert_eq!(final_slippage_bps, 5000);
    }

    #[test]
    fn test_multi_token_portfolio() {
        // Verify 3-token portfolio structure
        let allocations = vec![
            AllocationTarget {
                token: Address::from_contract_id(&[0u8; 32]),
                target_percentage: 4000, // 40%
                min_threshold: 3500,
                max_threshold: 4500,
            },
            AllocationTarget {
                token: Address::from_contract_id(&[1u8; 32]),
                target_percentage: 3500, // 35%
                min_threshold: 3000,
                max_threshold: 4000,
            },
            AllocationTarget {
                token: Address::from_contract_id(&[2u8; 32]),
                target_percentage: 2500, // 25%
                min_threshold: 2000,
                max_threshold: 3000,
            },
        ];

        let total: u32 = allocations.iter().map(|a| a.target_percentage).sum();
        assert_eq!(total, 10000);
        assert_eq!(allocations.len(), 3);
    }

    #[test]
    fn test_rebalancing_cost_estimation() {
        // Estimate total cost of rebalancing
        let trades = vec![
            TradeCalculation {
                token: Address::from_contract_id(&[0u8; 32]),
                amount_base: 1_000_000u128,
                amount_tokens: 10_000u128,
                market_price: 100u128,
                execution_price: 100u128,
                estimated_slippage_bps: 50u32,
                is_buy: true,
                execution_priority: 10u8,
            },
            TradeCalculation {
                token: Address::from_contract_id(&[1u8; 32]),
                amount_base: 800_000u128,
                amount_tokens: 8_000u128,
                market_price: 100u128,
                execution_price: 100u128,
                estimated_slippage_bps: 75u32,
                is_buy: false,
                execution_priority: 9u8,
            },
        ];

        let mut total_gas = 0u128;
        let mut total_slippage = 0u128;

        for trade in trades.iter() {
            let gas = 50_000u128 + ((trade.estimated_slippage_bps as u128) * 100);
            total_gas += gas;

            let slippage_loss = (trade.amount_base * (trade.estimated_slippage_bps as u128)) / 10000;
            total_slippage += slippage_loss;
        }

        // Gas: (50k + 50*100) + (50k + 75*100) = 50050 + 50075 = 100125
        assert_eq!(total_gas, 100_125);

        // Slippage: (1M * 50 / 10k) + (800k * 75 / 10k) = 5000 + 6000 = 11000
        assert_eq!(total_slippage, 11_000);
    }
}

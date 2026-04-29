# Phase 2: Rebalancing Logic - Developer Guide

## Quick Start

### 1. Analyze Current Portfolio Deviations

```rust
// Get current token positions with percentages
let positions = PortfolioRebalancerContract::get_positions(
    env,
    portfolio_owner,
    prices_vec,  // Current market prices
)?;

// Analyze deviations from targets
let deviations = PortfolioRebalancerContract::analyze_deviations(
    env,
    portfolio_owner,
    positions,
)?;

// Check if any token is out of range
for deviation in deviations.iter() {
    if !deviation.is_within_range {
        println!("Token {} needs rebalancing!", deviation.token);
        println!("  Current: {}%, Target: {}%",
            deviation.current_percentage,
            deviation.target_percentage
        );
        println!("  Deviation: {} bps", deviation.deviation_bps);
    }
}
```

### 2. Calculate Optimal Rebalancing Trades

```rust
// First, determine which trades are needed
let actions = PortfolioRebalancerContract::analyze_rebalance(
    env,
    portfolio_owner,
    positions,
)?;

// Calculate trades with slippage estimates
let trade_calculations = PortfolioRebalancerContract::calculate_trades(
    env,
    portfolio_owner,
    actions,
    prices_vec,        // Market prices
    liquidity_vec,     // Available liquidity per token
)?;

// Inspect trades before execution
for trade in trade_calculations.iter() {
    println!("Token: {}", trade.token);
    println!("  Action: {}", if trade.is_buy { "BUY" } else { "SELL" });
    println!("  Amount: {} base units", trade.amount_base);
    println!("  Market Price: {}", trade.market_price);
    println!("  Execution Price: {}", trade.execution_price);
    println!("  Estimated Slippage: {} bps", trade.estimated_slippage_bps);
    println!("  Priority: {}", trade.execution_priority);
}
```

### 3. Estimate Rebalancing Costs

```rust
// Before executing, check if rebalancing is cost-effective
let (gas_cost, slippage_loss) = PortfolioRebalancerContract::estimate_rebalance_cost(
    env,
    trade_calculations.clone(),
)?;

let total_portfolio_value = 1_000_000u128;
let cost_percentage = ((gas_cost + slippage_loss) * 10000) / total_portfolio_value;

println!("Estimated Costs:");
println!("  Gas Cost: {} stroops", gas_cost);
println!("  Slippage Loss: {} stroops", slippage_loss);
println!("  Total Cost: {} stroops ({:.2}% of portfolio)",
    gas_cost + slippage_loss,
    cost_percentage as f64 / 100.0
);

// Only proceed if cost is reasonable (e.g., < 0.5%)
if cost_percentage > 50 {
    println!("WARNING: Rebalancing cost is too high!");
    return;
}
```

### 4. Create and Execute Rebalancing Plan

```rust
// Create a rebalancing plan
let plan_id = PortfolioRebalancerContract::create_rebalance_plan(
    env,
    portfolio_owner,
    actions,
    100,  // Deadline: 100 ledgers from now (~10 minutes)
)?;

// Option A: Batch execution via ExecutionPlan
let execution_plan = RebalancingExecutor::create_execution_plan(
    env,
    plan_id,
    trades_for_execution,  // (token, amount, is_buy, max_slippage_bps)
    100,  // Target completion in 100 ledgers
)?;

// Execute batches one at a time (gas efficient)
loop {
    match RebalancingExecutor::execute_next_batch(
        env,
        plan_id,
        executor_address,
        current_market_price,
    ) {
        Ok(batch) => {
            println!("Batch {} executed at price {}", batch.batch_id, batch.actual_price);
            println!("  Actual Slippage: {} bps", batch.slippage_bps);
        }
        Err(ExecutorError::NoPendingBatches) => {
            println!("All batches executed!");
            break;
        }
        Err(e) => {
            println!("Batch execution failed: {:?}", e);
            break;
        }
    }
}

// Option B: All at once
let executions = RebalancingExecutor::execute_all_batches(
    env,
    plan_id,
    executor_address,
    prices_vec,  // Prices for all tokens
)?;

for execution in executions.iter() {
    println!("Executed {} for {}", execution.token, execution.actual_amount);
}
```

### 5. Monitor Execution Status

```rust
// Check plan status
let plan = RebalancingExecutor::get_execution_plan(env, plan_id)?;

println!("Plan Status: {:?}", plan.status);
println!("Completed: {}/{} batches", plan.completed_batches, plan.batches.len());
println!("Cost Estimate: {}", plan.total_cost_estimate);

// Get specific batch result
let batch = RebalancingExecutor::get_batch_result(env, plan_id, batch_id)?;

println!("Batch {} Results:", batch.batch_id);
println!("  Status: {:?}", batch.status);
println!("  Actual Price: {}", batch.actual_price);
println!("  Actual Amount: {}", batch.actual_amount);
println!("  Slippage: {} bps", batch.max_slippage_bps);
```

## Slippage Model Reference

### Understanding Slippage Calculation

```
Slippage is calculated as:
  slippage_bps = (trade_amount / available_liquidity) × slippage_factor

Risk Tolerance Factor:
  factor = (risk_tolerance × 100) + 500

Examples:
  - Risk Tolerance 1:  factor = 600  (0.6% per 100% of pool)
  - Risk Tolerance 5:  factor = 1000 (1% per 100% of pool)
  - Risk Tolerance 10: factor = 1500 (1.5% per 100% of pool)

Maximum Slippage: 5000 bps (5%) regardless of trade size
```

### Practical Example

```
Portfolio: 10,000 USDC
Token to Buy: 1,000 USDC worth of ETH
Risk Tolerance: 5
Available ETH Liquidity: 100,000 USDC equivalent

Slippage Calculation:
  slippage_factor = (5 × 100) + 500 = 1000
  slippage = (1,000 / 100,000) × 1000 = 10 bps (0.1%)

Execution Price:
  Market Price: 2,000 USDC/ETH
  Execution Price: 2,000 × (1 + 0.1%) = 2,002 USDC/ETH

Actual Amount Received:
  Expected: 1,000 / 2,000 = 0.5 ETH
  Actual: 1,000 / 2,002 = 0.4995 ETH
  Loss: 0.0005 ETH ≈ 1 USDC
```

## Common Patterns

### Pattern 1: Auto-Rebalance When Threshold Breached

```rust
pub fn auto_rebalance_if_needed(
    env: Env,
    portfolio_owner: Address,
) -> Result<Option<BytesN<32>>, PortfolioRebalancerError> {
    // Get current positions
    let positions = PortfolioRebalancerContract::get_positions(
        env, portfolio_owner, prices
    )?;

    // Check if rebalancing is needed
    match PortfolioRebalancerContract::analyze_rebalance(
        env, portfolio_owner, positions
    ) {
        Ok(actions) => {
            // Calculate trades
            let trades = PortfolioRebalancerContract::calculate_trades(
                env, portfolio_owner, actions, prices, liquidity
            )?;

            // Check cost-effectiveness
            let (gas, slippage) = PortfolioRebalancerContract::estimate_rebalance_cost(
                env, trades.clone()
            )?;

            if is_cost_effective(gas, slippage, total_value) {
                // Create and execute plan
                let plan_id = PortfolioRebalancerContract::create_rebalance_plan(
                    env, portfolio_owner, actions, 100
                )?;
                Ok(Some(plan_id))
            } else {
                Ok(None)  // Cost too high
            }
        }
        Err(PortfolioRebalancerError::RebalanceNotNeeded) => {
            Ok(None)  // Already balanced
        }
        Err(e) => Err(e),
    }
}
```

### Pattern 2: Price Update from Oracle

```rust
pub fn update_token_price(
    env: Env,
    token: Address,
    price: u128,
) -> Result<(), PortfolioRebalancerError> {
    // Called periodically by oracle service
    PortfolioRebalancerContract::update_price(env, token, price)
}

pub fn fetch_current_prices(
    env: Env,
    tokens: Vec<Address>,
) -> Result<Vec<u128>, PortfolioRebalancerError> {
    let mut prices = Vec::new(&env);
    for token in tokens.iter() {
        let (price, timestamp) = PortfolioRebalancerContract::get_last_price(
            env, token
        )?;
        // Optional: validate price freshness
        prices.push_back(price);
    }
    Ok(prices)
}
```

### Pattern 3: Progressive Rebalancing

```rust
pub fn progressive_rebalance(
    env: Env,
    plan_id: BytesN<32>,
    executor: Address,
    max_batches_per_call: u32,
) -> Result<u32, ExecutorError> {
    let mut batches_executed = 0u32;

    for _ in 0..max_batches_per_call {
        let execution_plan = RebalancingExecutor::get_execution_plan(env, plan_id)?;

        if execution_plan.status == ExecutionStatus::Completed {
            break;
        }

        // Get next market price (from oracle or input)
        let market_price = fetch_current_price(env)?;

        match RebalancingExecutor::execute_next_batch(
            env, plan_id, executor, market_price
        ) {
            Ok(_) => batches_executed += 1,
            Err(ExecutorError::NoPendingBatches) => break,
            Err(e) => return Err(e),
        }
    }

    Ok(batches_executed)
}
```

## Error Handling

```rust
match PortfolioRebalancerContract::calculate_trades(
    env, owner, actions, prices, liquidity
) {
    Ok(trades) => {
        // Process trades
    }
    Err(PortfolioRebalancerError::PortfolioNotFound) => {
        // Portfolio doesn't exist
    }
    Err(PortfolioRebalancerError::InvalidAllocation) => {
        // Token not in portfolio
    }
    Err(PortfolioRebalancerError::InvalidPriceFeed) => {
        // Price data missing or stale
    }
    Err(e) => {
        println!("Calculation error: {:?}", e);
    }
}

match RebalancingExecutor::execute_next_batch(
    env, plan_id, executor, price
) {
    Ok(batch) => {
        // Batch executed successfully
    }
    Err(ExecutorError::SlippageExceeded) => {
        // Price moved too much, batch failed
    }
    Err(ExecutorError::ExecutionTimeout) => {
        // Deadline passed, plan expired
    }
    Err(ExecutorError::NoPendingBatches) => {
        // All batches already executed
    }
    Err(e) => {
        println!("Execution error: {:?}", e);
    }
}
```

## Testing Guide

```rust
#[test]
fn test_deviation_analysis() {
    let env = soroban_sdk::test::Env::default();

    // Create portfolio with 2 allocations
    let positions = vec![
        TokenPosition { current_percentage: 4500, /* ... */ },
        TokenPosition { current_percentage: 5500, /* ... */ },
    ];

    // Should detect both are within thresholds
    // Modify one to be out of range and verify detection
}

#[test]
fn test_slippage_scaling_with_risk() {
    // Test that higher risk tolerance leads to higher slippage
    let low_risk = 1u8;
    let high_risk = 10u8;

    let low_factor = (low_risk as u128 * 100) + 500;  // 600
    let high_factor = (high_risk as u128 * 100) + 500; // 1500

    assert!(high_factor > low_factor);
}

#[test]
fn test_cost_effectiveness() {
    // Verify that cost calculation helps decide on rebalancing
    let small_portfolio_value = 10_000u128;
    let large_rebalancing_cost = 500u128;  // 5% cost

    // Should advise against rebalancing
    // vs.
    let large_portfolio_value = 1_000_000u128;
    let same_rebalancing_cost = 500u128;  // 0.05% cost

    // Should advise for rebalancing
}
```

## Performance Tips

1. **Batch Execution**: Use `execute_all_batches()` when possible to reduce overhead
2. **Price Updates**: Cache prices and reuse instead of fetching repeatedly
3. **Cost Estimation**: Calculate costs before creating execution plans
4. **Deadline**: Set reasonable deadlines (100-200 ledgers for multi-block execution)
5. **Risk Tolerance**: Set appropriately for your market conditions

## Next: Phase 3 Integration

Phase 3 adds risk management features that work with Phase 2:
- Stop-loss integration with rebalancing
- Maximum drawdown protection
- Volatility-based execution pausing
- Automated halt on critical alerts

See `contracts/src/risk_management.rs` for Phase 3 details.

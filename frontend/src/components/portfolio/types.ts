export interface TokenAllocation {
  token: string;
  symbol: string;
  targetPercentage: number;
  currentPercentage: number;
  balance: number;
  value: number;
  minThreshold: number;
  maxThreshold: number;
}

export interface PortfolioMetrics {
  totalValue: number;
  dayChangePercentage: number;
  dayChangeValue: number;
  weekChangePercentage: number;
  monthChangePercentage: number;
  allTimeHigh: number;
  allTimeLow: number;
  riskScore: number;
  sharpeRatio: number;
}

export interface PortfolioHealth {
  healthScore: number;
  riskLevel: number;
  haltStatus: 'active' | 'halted' | 'paused' | 'manual' | 'warning';
}

export interface RiskAlert {
  id: string;
  severity: 'info' | 'warning' | 'critical';
  type: string;
  message: string;
  timestamp: string;
  currentValue: number;
  threshold: number;
}

export interface RebalanceHistoryAction {
  token: string;
  action: 'buy' | 'sell';
  amount: number;
  value: number;
}

export interface RebalanceHistory {
  id: string;
  date: string;
  actions: RebalanceHistoryAction[];
  totalSlippage: number;
  executedBy: string;
}

'use client';

import {
    executePortfolioRebalance,
    fetchPortfolioOverview,
} from '@/lib/portfolio';
import { useEffect, useState } from 'react';
import {
    Bar,
    BarChart,
    CartesianGrid,
    Cell,
    Legend,
    Pie,
    PieChart,
    ResponsiveContainer,
    Tooltip,
    XAxis,
    YAxis
} from 'recharts';
import {
    PortfolioHealth,
    PortfolioMetrics,
    RebalanceHistory,
    RiskAlert,
    TokenAllocation,
} from './types';

const CHART_COLORS = [
  '#3b82f6',
  '#10b981',
  '#f59e0b',
  '#ef4444',
  '#8b5cf6',
  '#ec4899',
  '#06b6d4',
  '#14b8a6',
];

export function PortfolioDashboard() {
  const [allocations, setAllocations] = useState<TokenAllocation[]>([]);
  const [metrics, setMetrics] = useState<PortfolioMetrics>({
    totalValue: 0,
    dayChangePercentage: 0,
    dayChangeValue: 0,
    weekChangePercentage: 0,
    monthChangePercentage: 0,
    allTimeHigh: 0,
    allTimeLow: 0,
    riskScore: 0,
    sharpeRatio: 0,
  });
  const [health, setHealth] = useState<PortfolioHealth>({
    healthScore: 0,
    riskLevel: 0,
    haltStatus: 'active',
  });
  const [alerts, setAlerts] = useState<RiskAlert[]>([]);
  const [rebalanceHistory, setRebalanceHistory] = useState<RebalanceHistory[]>([]);
  const [isLoading, setIsLoading] = useState(true);
  const [activeTab, setActiveTab] = useState<'overview' | 'allocations' | 'alerts' | 'history'>('overview');
  const [rebalancingNeeded, setRebalancingNeeded] = useState(false);

  useEffect(() => {
    const loadPortfolioData = async () => {
      setIsLoading(true);

      try {
        const overview = await fetchPortfolioOverview();

        if (overview.allocations.length === 0) {
          // Fallback sample data while the wallet and smart contract client are wired.
          const fallbackAllocations: TokenAllocation[] = [
            {
              token: '0x1234567890abcdef',
              symbol: 'BTC',
              targetPercentage: 40,
              currentPercentage: 38,
              balance: 0.5,
              value: 22500,
              minThreshold: 35,
              maxThreshold: 45,
            },
            {
              token: '0xfedcba9876543210',
              symbol: 'ETH',
              targetPercentage: 35,
              currentPercentage: 37,
              balance: 5.2,
              value: 18200,
              minThreshold: 30,
              maxThreshold: 40,
            },
            {
              token: '0xabcdef1234567890',
              symbol: 'USDC',
              targetPercentage: 25,
              currentPercentage: 25,
              balance: 12500,
              value: 12500,
              minThreshold: 20,
              maxThreshold: 30,
            },
          ];

          const fallbackMetrics: PortfolioMetrics = {
            totalValue: 53200,
            dayChangePercentage: 2.35,
            dayChangeValue: 1230,
            weekChangePercentage: 5.12,
            monthChangePercentage: -3.45,
            allTimeHigh: 58900,
            allTimeLow: 28400,
            riskScore: 6.5,
            sharpeRatio: 1.24,
          };

          const fallbackAlerts: RiskAlert[] = [
            {
              id: '1',
              severity: 'warning',
              type: 'Deviation',
              message: 'BTC allocation below minimum threshold',
              timestamp: new Date(Date.now() - 3600000).toISOString(),
              currentValue: 38,
              threshold: 35,
            },
            {
              id: '2',
              severity: 'info',
              type: 'Volatility',
              message: 'ETH 24h volatility: 8.5%',
              timestamp: new Date(Date.now() - 7200000).toISOString(),
              currentValue: 8.5,
              threshold: 10,
            },
          ];

          const fallbackHistory: RebalanceHistory[] = [
            {
              id: '1',
              date: new Date(Date.now() - 86400000).toISOString(),
              actions: [
                { token: 'BTC', action: 'buy', amount: 0.05, value: 2250 },
                { token: 'ETH', action: 'sell', amount: 0.3, value: 1470 },
              ],
              totalSlippage: 12.5,
              executedBy: 'auto-rebalancer',
            },
          ];

          setAllocations(fallbackAllocations);
          setMetrics(fallbackMetrics);
          setHealth({
            healthScore: 75,
            riskLevel: 4,
            haltStatus: 'active',
          });
          setAlerts(fallbackAlerts);
          setRebalanceHistory(fallbackHistory);
          setRebalancingNeeded(true);
        } else {
          setAllocations(overview.allocations);
          setMetrics(overview.metrics);
          setHealth(overview.health);
          setAlerts(overview.alerts);
          setRebalanceHistory(overview.history);
          setRebalancingNeeded(overview.rebalancingNeeded);
        }
      } catch (error) {
        console.error('Failed to load portfolio data:', error);
      } finally {
        setIsLoading(false);
      }
    };

    loadPortfolioData();
  }, []);

  const handleRebalance = async () => {
    try {
      await executePortfolioRebalance();
      setRebalancingNeeded(false);
    } catch (error) {
      console.error('Rebalancing failed:', error);
    }
  };

  const pieData = allocations.map(alloc => ({
    name: alloc.symbol,
    value: alloc.currentPercentage,
  }));

  const deviationData = allocations.map(alloc => ({
    name: alloc.symbol,
    target: alloc.targetPercentage,
    current: alloc.currentPercentage,
    min: alloc.minThreshold,
    max: alloc.maxThreshold,
  }));

  const formatCurrency = (value: number) => {
    return new Intl.NumberFormat('en-US', {
      style: 'currency',
      currency: 'USD',
      minimumFractionDigits: 2,
    }).format(value);
  };

  const formatPercentage = (value: number) => {
    return `${value >= 0 ? '+' : ''}${value.toFixed(2)}%`;
  };

  if (isLoading) {
    return (
      <div className="flex items-center justify-center min-h-screen bg-gray-900">
        <div className="text-center">
          <div className="animate-spin rounded-full h-12 w-12 border-t-2 border-b-2 border-blue-500 mx-auto mb-4"></div>
          <p className="text-gray-300">Loading portfolio data...</p>
        </div>
      </div>
    );
  }

  return (
    <div className="min-h-screen bg-gray-900 text-white p-6">
      <div className="max-w-7xl mx-auto">
        {/* Header */}
        <div className="mb-8">
          <h1 className="text-4xl font-bold mb-2">Portfolio Dashboard</h1>
          <p className="text-gray-400">Manage and monitor your multi-token portfolio</p>
        </div>

        {/* Key Metrics */}
        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-4 mb-8">
          <div className="bg-gray-800 rounded-lg p-6 border border-gray-700">
            <p className="text-gray-400 text-sm mb-1">Total Portfolio Value</p>
            <p className="text-3xl font-bold mb-2">{formatCurrency(metrics.totalValue)}</p>
            <p className={`text-sm ${metrics.dayChangePercentage >= 0 ? 'text-green-400' : 'text-red-400'}`}>
              {formatPercentage(metrics.dayChangePercentage)} today
            </p>
          </div>

          <div className="bg-gray-800 rounded-lg p-6 border border-gray-700">
            <p className="text-gray-400 text-sm mb-1">24h Change</p>
            <p className="text-2xl font-bold mb-2">{formatCurrency(metrics.dayChangeValue)}</p>
            <p className="text-sm text-gray-400">
              Week: {formatPercentage(metrics.weekChangePercentage)}
            </p>
          </div>

          <div className="bg-gray-800 rounded-lg p-6 border border-gray-700">
            <p className="text-gray-400 text-sm mb-1">Risk Score</p>
            <p className="text-3xl font-bold mb-2">{metrics.riskScore.toFixed(1)}/10</p>
            <p className="text-sm text-gray-400">Sharpe Ratio: {metrics.sharpeRatio.toFixed(2)}</p>
          </div>

          <div className="bg-gray-800 rounded-lg p-6 border border-gray-700">
            <p className="text-gray-400 text-sm mb-1">Portfolio Health</p>
            <p className="text-3xl font-bold mb-2">{health.healthScore}%</p>
            <p className="text-sm text-gray-400">Risk Level: {health.riskLevel}/10</p>
            <span className={`inline-flex items-center px-3 py-1 rounded-full text-xs font-semibold mt-3 ${
              health.haltStatus === 'active'
                ? 'bg-emerald-900 text-emerald-300'
                : health.haltStatus === 'halted'
                ? 'bg-red-900 text-red-300'
                : health.haltStatus === 'paused'
                ? 'bg-yellow-900 text-yellow-300'
                : 'bg-slate-900 text-slate-300'
            }`}>
              {health.haltStatus.toUpperCase()}
            </span>
          </div>

          <div className="bg-gray-800 rounded-lg p-6 border border-gray-700">
            <p className="text-gray-400 text-sm mb-1">All-Time Range</p>
            <p className="text-sm font-semibold mb-2">
              High: {formatCurrency(metrics.allTimeHigh)}
            </p>
            <p className="text-sm text-gray-400">Low: {formatCurrency(metrics.allTimeLow)}</p>
          </div>
        </div>

        {/* Rebalancing Alert */}
        {rebalancingNeeded && (
          <div className="bg-blue-900 border border-blue-700 rounded-lg p-4 mb-8 flex items-center justify-between">
            <div>
              <p className="font-semibold text-blue-100">Rebalancing Needed</p>
              <p className="text-blue-200 text-sm">
                One or more allocations have deviated from target ranges
              </p>
            </div>
            <button
              onClick={handleRebalance}
              className="bg-blue-600 hover:bg-blue-700 text-white px-6 py-2 rounded-lg font-semibold transition"
            >
              Rebalance Now
            </button>
          </div>
        )}

        {/* Tabs */}
        <div className="flex space-x-4 mb-6 border-b border-gray-700">
          <button
            onClick={() => setActiveTab('overview')}
            className={`px-4 py-2 font-semibold transition ${
              activeTab === 'overview'
                ? 'text-blue-400 border-b-2 border-blue-400'
                : 'text-gray-400 hover:text-white'
            }`}
          >
            Overview
          </button>
          <button
            onClick={() => setActiveTab('allocations')}
            className={`px-4 py-2 font-semibold transition ${
              activeTab === 'allocations'
                ? 'text-blue-400 border-b-2 border-blue-400'
                : 'text-gray-400 hover:text-white'
            }`}
          >
            Allocations
          </button>
          <button
            onClick={() => setActiveTab('alerts')}
            className={`px-4 py-2 font-semibold transition relative ${
              activeTab === 'alerts'
                ? 'text-blue-400 border-b-2 border-blue-400'
                : 'text-gray-400 hover:text-white'
            }`}
          >
            Alerts
            {alerts.length > 0 && (
              <span className="absolute top-0 right-0 bg-red-500 text-white text-xs rounded-full w-5 h-5 flex items-center justify-center">
                {alerts.length}
              </span>
            )}
          </button>
          <button
            onClick={() => setActiveTab('history')}
            className={`px-4 py-2 font-semibold transition ${
              activeTab === 'history'
                ? 'text-blue-400 border-b-2 border-blue-400'
                : 'text-gray-400 hover:text-white'
            }`}
          >
            History
          </button>
        </div>

        {/* Tab Content */}
        <div className="bg-gray-800 rounded-lg border border-gray-700 p-6">
          {activeTab === 'overview' && (
            <div className="grid grid-cols-1 lg:grid-cols-2 gap-8">
              {/* Pie Chart - Current Allocation */}
              <div>
                <h3 className="text-xl font-semibold mb-4">Current Allocation</h3>
                <ResponsiveContainer width="100%" height={300}>
                  <PieChart>
                    <Pie
                      data={pieData}
                      cx="50%"
                      cy="50%"
                      labelLine={false}
                      label={({ name, value }) => `${name}: ${value}%`}
                      outerRadius={100}
                      fill="#8884d8"
                      dataKey="value"
                    >
                      {pieData.map((entry, index) => (
                        <Cell key={`cell-${index}`} fill={CHART_COLORS[index % CHART_COLORS.length]} />
                      ))}
                    </Pie>
                    <Tooltip formatter={(value) => `${value}%`} />
                  </PieChart>
                </ResponsiveContainer>
              </div>

              {/* Bar Chart - Target vs Current */}
              <div>
                <h3 className="text-xl font-semibold mb-4">Target vs Current Allocation</h3>
                <ResponsiveContainer width="100%" height={300}>
                  <BarChart data={deviationData}>
                    <CartesianGrid strokeDasharray="3 3" stroke="#444" />
                    <XAxis dataKey="name" stroke="#999" />
                    <YAxis stroke="#999" />
                    <Tooltip
                      contentStyle={{ backgroundColor: '#333', border: '1px solid #666' }}
                      formatter={(value) => `${value}%`}
                    />
                    <Legend />
                    <Bar dataKey="target" fill="#3b82f6" name="Target" />
                    <Bar dataKey="current" fill="#10b981" name="Current" />
                  </BarChart>
                </ResponsiveContainer>
              </div>
            </div>
          )}

          {activeTab === 'allocations' && (
            <div>
              <h3 className="text-xl font-semibold mb-4">Token Allocations</h3>
              <div className="overflow-x-auto">
                <table className="w-full text-sm">
                  <thead>
                    <tr className="border-b border-gray-600">
                      <th className="text-left py-3 px-4">Token</th>
                      <th className="text-right py-3 px-4">Balance</th>
                      <th className="text-right py-3 px-4">Value</th>
                      <th className="text-right py-3 px-4">Target %</th>
                      <th className="text-right py-3 px-4">Current %</th>
                      <th className="text-right py-3 px-4">Min - Max</th>
                      <th className="text-center py-3 px-4">Status</th>
                    </tr>
                  </thead>
                  <tbody>
                    {allocations.map((alloc, idx) => {
                      const isOutOfRange =
                        alloc.currentPercentage < alloc.minThreshold ||
                        alloc.currentPercentage > alloc.maxThreshold;
                      return (
                        <tr key={idx} className="border-b border-gray-700 hover:bg-gray-700 transition">
                          <td className="py-3 px-4 font-semibold">{alloc.symbol}</td>
                          <td className="text-right py-3 px-4">{alloc.balance.toFixed(4)}</td>
                          <td className="text-right py-3 px-4">{formatCurrency(alloc.value)}</td>
                          <td className="text-right py-3 px-4">{alloc.targetPercentage}%</td>
                          <td className={`text-right py-3 px-4 font-semibold ${
                            isOutOfRange ? 'text-yellow-400' : 'text-green-400'
                          }`}>
                            {alloc.currentPercentage}%
                          </td>
                          <td className="text-right py-3 px-4 text-gray-400">
                            {alloc.minThreshold}% - {alloc.maxThreshold}%
                          </td>
                          <td className="text-center py-3 px-4">
                            <span className={`px-3 py-1 rounded-full text-xs font-semibold ${
                              isOutOfRange
                                ? 'bg-yellow-900 text-yellow-200'
                                : 'bg-green-900 text-green-200'
                            }`}>
                              {isOutOfRange ? 'Rebalance' : 'On Target'}
                            </span>
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            </div>
          )}

          {activeTab === 'alerts' && (
            <div>
              <h3 className="text-xl font-semibold mb-4">Risk Alerts</h3>
              {alerts.length === 0 ? (
                <p className="text-gray-400">No active alerts</p>
              ) : (
                <div className="space-y-3">
                  {alerts.map(alert => (
                    <div
                      key={alert.id}
                      className={`p-4 rounded-lg border ${
                        alert.severity === 'critical'
                          ? 'bg-red-900 border-red-700'
                          : alert.severity === 'warning'
                          ? 'bg-yellow-900 border-yellow-700'
                          : 'bg-blue-900 border-blue-700'
                      }`}
                    >
                      <div className="flex items-start justify-between">
                        <div>
                          <p className="font-semibold">{alert.type}</p>
                          <p className="text-sm mt-1">{alert.message}</p>
                          <p className="text-xs text-gray-300 mt-2">
                            Current: {alert.currentValue} | Threshold: {alert.threshold}
                          </p>
                        </div>
                        <span className={`px-2 py-1 rounded text-xs font-semibold ${
                          alert.severity === 'critical'
                            ? 'bg-red-800 text-red-200'
                            : alert.severity === 'warning'
                            ? 'bg-yellow-800 text-yellow-200'
                            : 'bg-blue-800 text-blue-200'
                        }`}>
                          {alert.severity.toUpperCase()}
                        </span>
                      </div>
                      <p className="text-xs text-gray-400 mt-2">
                        {new Date(alert.timestamp).toLocaleString()}
                      </p>
                    </div>
                  ))}
                </div>
              )}
            </div>
          )}

          {activeTab === 'history' && (
            <div>
              <h3 className="text-xl font-semibold mb-4">Rebalancing History</h3>
              {rebalanceHistory.length === 0 ? (
                <p className="text-gray-400">No rebalancing history</p>
              ) : (
                <div className="space-y-4">
                  {rebalanceHistory.map(record => (
                    <div key={record.id} className="border border-gray-700 rounded-lg p-4">
                      <div className="flex items-center justify-between mb-3">
                        <p className="font-semibold">
                          {new Date(record.date).toLocaleDateString()}
                        </p>
                        <p className="text-sm text-gray-400">
                          Executed by: {record.executedBy}
                        </p>
                      </div>
                      <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-3">
                        {record.actions.map((action, idx) => (
                          <div key={idx} className="bg-gray-700 rounded p-3">
                            <p className="font-semibold">{action.token}</p>
                            <p className={`text-sm ${
                              action.action === 'buy' ? 'text-green-400' : 'text-red-400'
                            }`}>
                              {action.action.toUpperCase()} {action.amount}
                            </p>
                            <p className="text-xs text-gray-400">{formatCurrency(action.value)}</p>
                          </div>
                        ))}
                      </div>
                      <p className="text-sm text-gray-400 mt-3">
                        Total Slippage: {record.totalSlippage.toFixed(2)} bps
                      </p>
                    </div>
                  ))}
                </div>
              )}
            </div>
          )}
        </div>
      </div>
    </div>
  );
}

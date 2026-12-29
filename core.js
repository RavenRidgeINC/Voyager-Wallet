(function registerVoyager(root) {
  "use strict";

  // Synthetic balances and fixed preview fees, in each asset's smallest unit.
  const networks = [
    {
      chain: "bitcoin", name: "Bitcoin", account: "Demo BTC account",
      native: { symbol: "BTC", decimals: 8, balance: 8_420_000n, fee: 1_500n },
    },
    {
      chain: "ethereum", name: "Ethereum", account: "Demo Ethereum account",
      native: { symbol: "ETH", decimals: 18, balance: 1_245_000_000_000_000_000n, fee: 420_000_000_000_000n },
      tokens: [
        { contract: "demo-usdc-ethereum-v1", symbol: "USDC", decimals: 6, balance: 1_240_750_000n, fee: 1_260_000_000_000_000n },
      ],
    },
    {
      chain: "base", name: "Base", account: "Demo Base account",
      native: { symbol: "ETH", decimals: 18, balance: 40_000_000_000_000n, fee: 20_000_000_000_000n },
      tokens: [
        { contract: "demo-usdc-base-v1", symbol: "USDC", decimals: 6, balance: 356_400_000n, fee: 80_000_000_000_000n },
      ],
    },
    {
      chain: "solana", name: "Solana", account: "Demo SOL account",
      native: { symbol: "SOL", decimals: 9, balance: 12_750_000_000n, fee: 5_000n },
    },
    {
      chain: "near", name: "NEAR", account: "Demo NEAR account",
      native: { symbol: "NEAR", decimals: 24, balance: 48_500_000_000_000_000_000_000_000n, fee: 100_000_000_000_000_000_000n },
    },
    {
      chain: "monero", name: "Monero", account: "Demo XMR account",
      native: { symbol: "XMR", decimals: 12, balance: 2_620_000_000_000n, fee: 30_000_000n },
    },
  ];

  const assets = new Map();
  for (const { chain, name, account, native, tokens = [] } of networks) {
    assets.set(`${chain}/native`, { ...native, network: name, account, kind: "native", feeAsset: native });
    for (const token of tokens) {
      assets.set(`${chain}/contract:${token.contract}`, {
        ...token, network: name, account, kind: "token", feeAsset: native,
      });
    }
  }

  function displayUnits(units, decimals) {
    const digits = units.toString().padStart(decimals + 1, "0");
    const whole = digits.slice(0, -decimals);
    const fraction = digits.slice(-decimals).replace(/0+$/, "");
    return fraction ? `${whole}.${fraction}` : whole;
  }

  function parseUnits(input, { decimals, symbol }) {
    if (typeof input !== "string") {
      throw new Error("Enter an amount in decimal format.");
    }
    const amount = input.trim();
    if (amount.length > 128 || !/^(?:\d+(?:[.,]\d+)?|[.,]\d+)$/.test(amount)) {
      throw new Error("Enter a positive amount in decimal format.");
    }
    const [whole, fraction = ""] = amount.split(/[.,]/);
    if (fraction.length > decimals) {
      throw new Error(`${symbol} supports up to ${decimals} decimal places.`);
    }
    const units = BigInt(whole + fraction.padEnd(decimals, "0"));
    if (units === 0n) {
      throw new Error("Amount must be greater than zero.");
    }
    return units;
  }

  function positions() {
    return Array.from(assets, ([id, { network, symbol, balance, decimals, account, kind }]) => ({
      id, network, symbol, amount: displayUnits(balance, decimals), account, kind,
    }));
  }

  function preview(id, amountString) {
    const asset = assets.get(id);
    if (!asset) {
      throw new Error("Asset not found.");
    }
    const { network, symbol, decimals, balance, kind, fee, feeAsset } = asset;
    const units = parseUnits(amountString, asset);
    if (units > balance) {
      throw new Error(`Your ${symbol} balance on ${network} is too low for this amount.`);
    }

    const nativeSpend = kind === "native" ? units : 0n;
    if (nativeSpend + fee > feeAsset.balance) {
      const deficit = displayUnits(nativeSpend + fee - feeAsset.balance, feeAsset.decimals);
      throw new Error(`Your ${feeAsset.symbol} balance on ${network} is too low to cover the network fee. You need ${deficit} more ${feeAsset.symbol}.`);
    }

    return {
      amount: displayUnits(units, decimals),
      remaining: displayUnits(balance - units - (kind === "native" ? fee : 0n), decimals),
      fee: displayUnits(fee, feeAsset.decimals),
      feeSymbol: feeAsset.symbol,
      network,
      symbol,
    };
  }

  const voyager = Object.freeze({ positions, preview });
  if (typeof module === "object" && module.exports) {
    module.exports = voyager;
  } else {
    root.Voyager = voyager;
  }
})(globalThis);

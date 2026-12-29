(function registerVoyager(root) {
  "use strict";

  // Synthetic balances and fixed preview fees, in each asset's smallest unit.
  const networks = [
    {
      chain: "bitcoin", name: "Bitcoin", account: "Akun BTC demo",
      native: { symbol: "BTC", decimals: 8, balance: 8_420_000n, fee: 1_500n },
    },
    {
      chain: "ethereum", name: "Ethereum", account: "Akun Ethereum demo",
      native: { symbol: "ETH", decimals: 18, balance: 1_245_000_000_000_000_000n, fee: 420_000_000_000_000n },
      tokens: [
        { contract: "demo-usdc-ethereum-v1", symbol: "USDC", decimals: 6, balance: 1_240_750_000n, fee: 1_260_000_000_000_000n },
      ],
    },
    {
      chain: "base", name: "Base", account: "Akun Base demo",
      native: { symbol: "ETH", decimals: 18, balance: 40_000_000_000_000n, fee: 20_000_000_000_000n },
      tokens: [
        { contract: "demo-usdc-base-v1", symbol: "USDC", decimals: 6, balance: 356_400_000n, fee: 80_000_000_000_000n },
      ],
    },
    {
      chain: "solana", name: "Solana", account: "Akun SOL demo",
      native: { symbol: "SOL", decimals: 9, balance: 12_750_000_000n, fee: 5_000n },
    },
    {
      chain: "near", name: "NEAR", account: "Akun NEAR demo",
      native: { symbol: "NEAR", decimals: 24, balance: 48_500_000_000_000_000_000_000_000n, fee: 100_000_000_000_000_000_000n },
    },
    {
      chain: "monero", name: "Monero", account: "Akun XMR demo",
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
      throw new Error("Masukkan jumlah dalam format desimal.");
    }
    const amount = input.trim();
    if (amount.length > 128 || !/^(?:\d+(?:[.,]\d+)?|[.,]\d+)$/.test(amount)) {
      throw new Error("Masukkan jumlah positif dalam format desimal.");
    }
    const [whole, fraction = ""] = amount.split(/[.,]/);
    if (fraction.length > decimals) {
      throw new Error(`${symbol} mendukung maksimal ${decimals} angka desimal.`);
    }
    const units = BigInt(whole + fraction.padEnd(decimals, "0"));
    if (units === 0n) {
      throw new Error("Jumlah harus lebih dari nol.");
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
      throw new Error("Aset tidak ditemukan.");
    }
    const { network, symbol, decimals, balance, kind, fee, feeAsset } = asset;
    const units = parseUnits(amountString, asset);
    if (units > balance) {
      throw new Error(`Saldo ${symbol} di ${network} tidak cukup untuk jumlah ini.`);
    }

    const nativeSpend = kind === "native" ? units : 0n;
    if (nativeSpend + fee > feeAsset.balance) {
      const deficit = displayUnits(nativeSpend + fee - feeAsset.balance, feeAsset.decimals);
      throw new Error(`Saldo ${feeAsset.symbol} di ${network} tidak cukup untuk membayar biaya jaringan. Kurang ${deficit.replace(".", ",")} ${feeAsset.symbol}.`);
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

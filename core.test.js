"use strict";

const assert = require("node:assert/strict");
const { readFileSync } = require("node:fs");
const { test } = require("node:test");
const { runInNewContext } = require("node:vm");
const Voyager = require("./core.js");

const positionId = (network, symbol) => Voyager.positions()
  .find((position) => position.network === network && position.symbol === symbol).id;

const expectedAssets = [
  ["Bitcoin", "BTC", "native"],
  ["Ethereum", "ETH", "native"],
  ["Ethereum", "USDC", "token"],
  ["Base", "ETH", "native"],
  ["Base", "USDC", "token"],
  ["Solana", "SOL", "native"],
  ["NEAR", "NEAR", "native"],
  ["Monero", "XMR", "native"],
];

test("portfolio exposes distinct chain and contract IDs and synthetic positions", () => {
  const positions = Voyager.positions();
  assert.deepEqual(positions.map(({ network, symbol, kind }) => [network, symbol, kind]), expectedAssets);
  assert.equal(new Set(positions.map(({ id }) => id)).size, expectedAssets.length);
  for (const { id, account, amount, kind } of positions) {
    assert.match(id, kind === "native" ? /^[a-z]+\/native$/ : /^[a-z]+\/contract:demo-/);
    assert.match(account, /^Akun .+ demo$/);
    assert.match(amount, /^\d+(?:\.\d+)?$/);
  }
  positions[0].amount = "0";
  assert.equal(Voyager.positions()[0].amount, "0.0842");
});

test("native previews deduct the fee and preserve the smallest units", () => {
  const bitcoin = positionId("Bitcoin", "BTC");
  assert.deepEqual(Voyager.preview(bitcoin, "0.08418499"), {
    amount: "0.08418499", remaining: "0.00000001", fee: "0.000015", feeSymbol: "BTC", network: "Bitcoin", symbol: "BTC",
  });
  assert.equal(Voyager.preview(bitcoin, "0.084185").remaining, "0");
  assert.throws(() => Voyager.preview(bitcoin, "0.08418501"), /biaya jaringan/);
  const near = positionId("NEAR", "NEAR");
  assert.equal(Voyager.preview(near, "48.499899999999999999999999").remaining, "0.000000000000000000000001");
});

test("ERC-20 previews use the gas reserve on their own network", () => {
  const ethereumUsdc = positionId("Ethereum", "USDC");
  const baseUsdc = positionId("Base", "USDC");
  assert.deepEqual(Voyager.preview(ethereumUsdc, "10,25"), {
    amount: "10.25", remaining: "1230.5", fee: "0.00126", feeSymbol: "ETH", network: "Ethereum", symbol: "USDC",
  });
  assert.equal(Voyager.preview(ethereumUsdc, "1240.75").remaining, "0");
  assert.throws(() => Voyager.preview(baseUsdc, "10.25"), /Saldo ETH di Base.*biaya jaringan.*Kurang 0,00004 ETH/);
  assert.equal(Voyager.positions().find(({ id }) => id === ethereumUsdc).amount, "1240.75");
});

test("invalid input gets actionable Indonesian errors", () => {
  const usdc = positionId("Ethereum", "USDC");
  for (const amount of [null, 1, "", "-1", "1e2", "1.000,00", "NaN"]) {
    assert.throws(() => Voyager.preview(usdc, amount), /format desimal/);
  }
  assert.throws(() => Voyager.preview(usdc, "0.000000"), /lebih dari nol/);
  assert.throws(() => Voyager.preview(usdc, "0.0000001"), /maksimal 6 angka desimal/);
  assert.throws(() => Voyager.preview(usdc, "1240.750001"), /Saldo USDC di Ethereum tidak cukup/);
  assert.throws(() => Voyager.preview("toString", "1"), /Aset tidak ditemukan/);
});

test("classic script installs the browser API without CommonJS", () => {
  const sandbox = {};
  runInNewContext(readFileSync(require.resolve("./core.js"), "utf8"), sandbox);
  assert.equal(sandbox.Voyager.positions().length, expectedAssets.length);
  assert.equal(sandbox.Voyager.preview(positionId("Solana", "SOL"), ".5").fee, "0.000005");
});

test("preview shows the interpreted amount without grouping", () => {
  const id = positionId("Ethereum", "USDC");
  assert.equal(Voyager.preview(id, "1.000").amount, "1");
  assert.equal(Voyager.preview(id, "1000").amount, "1000");
});

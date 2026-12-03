/**
 * windows/index.js — NetVision V2
 * Windows platform driver bundle.
 */

module.exports = {
  platform: "win32",
  network: require("./network"),
  devices: require("./devices"),
  tshark: require("./tshark")
};

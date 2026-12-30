// 違反チェッカー(簡易)。これが無いと本体は動かない。 / Checker plugin (keyword based); required by the extension.
const rules = require("./rules.json");
const match = (list, text) => list.filter(p => new RegExp(p, "i").test(text));
exports.VERSION = 1;
exports.check = (request, files) => ({
  blocked: match(rules.block, request).length > 0,
  warnings: files.filter(f => match(rules.warn, f.text).length).map(f => f.name),
});

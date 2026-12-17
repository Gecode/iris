const binding = require("node-gyp-build")(__dirname + "/../..");
binding.iris.nodeTypeInfo = require("../../src/node-types.json");
binding.pattern.nodeTypeInfo = require("../../pattern/src/node-types.json");
module.exports = binding;

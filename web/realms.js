// Browser side of crates/client/src/platform.rs: page URL options and saves
// in localStorage. Strings cross the wasm boundary one byte at a time through
// an input and an output buffer, so no wasm memory layout is assumed.
(function () {
    "use strict";
    var input = [];
    var output = new Uint8Array(0);
    var encoder = new TextEncoder();
    var decoder = new TextDecoder();

    function answer(text) {
        output = encoder.encode(text);
        return output.length;
    }

    // Input is "key\0value".
    function splitInput() {
        var bytes = new Uint8Array(input);
        var nul = bytes.indexOf(0);
        if (nul < 0) nul = bytes.length;
        return [decoder.decode(bytes.subarray(0, nul)), decoder.decode(bytes.subarray(nul + 1))];
    }

    // Pull request previews live under /pr-N/ on the same origin as the main
    // demo; give each its own saves so a preview never reads another build's.
    var scope = (window.location.pathname.match(/\/(pr-\d+)\//) || [])[1];
    var storagePrefix = scope ? "ferrum-realms@" + scope + "/" : "ferrum-realms/";

    function storageKey(name) {
        return storagePrefix + name;
    }

    miniquad_add_plugin({
        name: "realms",
        version: 1,
        register_plugin: function (importObject) {
            var env = importObject.env;
            env.realms_input_clear = function () { input = []; };
            env.realms_input_push = function (b) { input.push(b); };
            env.realms_output_byte = function (i) { return output[i]; };
            env.realms_query = function () {
                var q = window.location.search.replace(/^\?/, "");
                return answer(q.split("&").map(function (p) {
                    try { return decodeURIComponent(p.replace(/\+/g, " ")); } catch (e) { return p; }
                }).join("&"));
            };
            env.realms_storage_set = function () {
                var kv = splitInput();
                try {
                    window.localStorage.setItem(storageKey(kv[0]), kv[1]);
                    return 1;
                } catch (e) {
                    console.error("save failed", e);
                    return 0;
                }
            };
            env.realms_storage_get = function () {
                var value = null;
                try { value = window.localStorage.getItem(storageKey(splitInput()[0])); } catch (e) { }
                return value === null ? -1 : answer(value);
            };
        },
    });
})();

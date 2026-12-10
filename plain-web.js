// Plain in the browser: connects the Plain player (plain.wasm) to the page.
// Set window.PLAIN_CODE before load("plain.wasm") to run code from the page.
// Set window.plainOutput = function (line) {...} to receive what the program says.
(function () {
  "use strict";
  const enc = new TextEncoder();
  const dec = new TextDecoder();
  let answer = new Uint8Array(0);
  const code = () => enc.encode(window.PLAIN_CODE || "");
  const view = (ptr, len) => new Uint8Array(wasm_memory.buffer, ptr, len);
  miniquad_add_plugin({
    name: "plain",
    version: 1,
    register_plugin: function (importObject) {
      importObject.env.plain_print = function (ptr, len) {
        const s = dec.decode(view(ptr, len).slice());
        console.log(s);
        if (typeof window.plainOutput === "function") window.plainOutput(s);
      };
      importObject.env.plain_ask = function (ptr, len) {
        const q = dec.decode(view(ptr, len).slice());
        const a = window.prompt(q);
        if (a === null) return -1;
        answer = enc.encode(a);
        return answer.length;
      };
      importObject.env.plain_answer_read = function (ptr, len) {
        view(ptr, len).set(answer.subarray(0, len));
      };
      importObject.env.plain_code_len = function () {
        return code().length;
      };
      importObject.env.plain_code_read = function (ptr, len) {
        view(ptr, len).set(code().subarray(0, len));
      };
    },
  });
})();

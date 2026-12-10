// Small Plain syntax colouring for the website.
const PLAIN_CMDS = "set|let|remember|say|print|show|add|subtract|multiply|divide|increase|decrease|remove|delete|clear|insert|sort|reverse|shuffle|make|ask|read|write|save|append|wait|load|move|turn|keep|play|shake|hide|draw|background|screen|theme|go|title|heading|subtitle|text|button|checkbox|toggle|slider|dropdown|row|column|card|scroll|spacer|divider|image|progress|link|reply|serve|open|put|point|resume|pause|use|start";
const PLAIN_KWS = "if|then|otherwise|else|end|repeat|times|while|until|forever|for|each|in|from|to|stop|skip|give|back|try|fails|fail|every|frame|when|and|or|not|is|of|by|as|with|called|sized|colored|bound|at|yes|no|nothing";
function plainHighlight(src) {
  const esc = (s) => s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
  return src.split("\n").map((line) => {
    let out = "", i = 0;
    while (i < line.length) {
      const rest = line.slice(i);
      let m;
      if (rest[0] === "#") { out += '<span class="c">' + esc(rest) + "</span>"; break; }
      if (rest[0] === '"') {
        const end = rest.indexOf('"', 1);
        const s = end < 0 ? rest : rest.slice(0, end + 1);
        out += '<span class="s">' + esc(s) + "</span>"; i += s.length; continue;
      }
      if ((m = rest.match(/^\d[\d_]*(\.\d+)?/))) { out += '<span class="n">' + m[0] + "</span>"; i += m[0].length; continue; }
      if ((m = rest.match(/^[A-Za-z_][A-Za-z0-9_]*/))) {
        const w = m[0], lw = w.toLowerCase();
        const first = line.slice(0, i).trim() === "";
        if (first && new RegExp("^(" + PLAIN_CMDS + ")$").test(lw)) out += '<span class="m">' + w + "</span>";
        else if (new RegExp("^(" + PLAIN_KWS + ")$").test(lw)) out += '<span class="k">' + w + "</span>";
        else out += esc(w);
        i += w.length; continue;
      }
      out += esc(rest[0]); i += 1;
    }
    return out;
  }).join("\n");
}
document.querySelectorAll("pre.code[data-plain]").forEach((el) => { el.innerHTML = plainHighlight(el.textContent.replace(/^\n/, "")); });

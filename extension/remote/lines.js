// Newline-framed JSON on the hub's socket: the windows, Link clients and job runners all speak it.
// A message can be megabytes long (a whole chat for a phone), and the socket hands it over in
// chunks of a few kilobytes. Adding each chunk to a string and searching that string again from
// its start copies and scans the whole message once per chunk: an 8 MB chat in 8 KB chunks is a
// thousand passes over megabytes, which took a window's answer to 15-20 seconds. Here the chunks
// are kept as they came, only the new one is searched for the end of the line, and the parts are
// joined once. Joining bytes, not strings, also keeps a character cut between two chunks whole.

/**
 * A `data` handler that calls `onLine(text)` for each whole line. Returns false (and keeps
 * nothing) once more than `limit` bytes wait for their line's end, so the caller can close a
 * connection that sends no end; 0 means no limit.
 */
function lineReader(onLine, limit = 0) {
  let parts = [];
  let size = 0;
  return (chunk) => {
    const data = typeof chunk === 'string' ? Buffer.from(chunk, 'utf8') : chunk;
    let start = 0;
    let at;
    while ((at = data.indexOf(10, start)) >= 0) {
      const piece = data.subarray(start, at);
      const line = parts.length ? Buffer.concat([...parts, piece], size + piece.length) : piece;
      parts = [];
      size = 0;
      start = at + 1;
      onLine(line.toString('utf8'));
    }
    if (start < data.length) {
      parts.push(data.subarray(start));
      size += data.length - start;
      if (limit && size > limit) { parts = []; size = 0; return false; }
    }
    return true;
  };
}

module.exports = { lineReader };

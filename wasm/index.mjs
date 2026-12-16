/** Works with a browser ArrayBuffer or Node Uint8Array. No ambient I/O. */
export async function load(bytes) {
  const {instance} = await WebAssembly.instantiate(bytes, {});
  const api=instance.exports, enc=new TextEncoder(), dec=new TextDecoder();
  function call(method, request) {
    const data=enc.encode(JSON.stringify(request));
    const input=api.reserve(data.length);
    if (!input) throw new RangeError("16 MiB request limit");
    new Uint8Array(api.memory.buffer,input,data.length).set(data);
    const error=api[method]();
    const out=new Uint8Array(api.memory.buffer,api.output_ptr(),api.output_len()).slice();
    if (method==="export_bytes" && !error) return out;
    const value=JSON.parse(dec.decode(out));
    if (method==="export_bytes") throw Object.assign(new Error(value.error.message),value.error);
    return value;
  }
  return {calculate:r=>call("calculate",r),validate:r=>call("validate",r),exportBytes:r=>call("export_bytes",r)};
}

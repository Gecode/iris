import { IrisError, Spec } from "gecode-iris";

const spec = Spec.parse("n: int\nrow: [n] int\n", "example.iris");

export default {
  async fetch(request: Request): Promise<Response> {
    try {
      const data = spec.read(new Uint8Array(await request.arrayBuffer()), "request body");
      return new Response(data.toCanonicalJSON(), {
        headers: { "Content-Type": "application/json" },
      });
    } catch (error) {
      if (!(error instanceof IrisError)) throw error;
      return new Response(error.toCanonicalJSON(), {
        status: 422,
        headers: { "Content-Type": "application/json" },
      });
    }
  },
};

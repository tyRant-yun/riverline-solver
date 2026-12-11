import contextlib
import copy
import io
import unittest
import generation_gate as gate

REF="1"*40
HEAD="2"*40
A="a"*64
B="b"*64
C="c"*64
D="d"*64

def sample():
    lock={"request_sha256":A,"tree_sha256":B,"weights_sha256":C,
          "rule_id":"dcfr-focus-no-restarts","precision":"f64","audit_id":"exact-seat-br",
          "audit_every":20,"pot_cbb":2000,"target_cbb":2,
          "host_id":"SYNTHETIC","pinned_threads":1,"memory_cap_bytes":100,
          "range_counts":[576,407],"public_nodes":11115,
          "output_contract":"canonical-complete-query","clock_boundary":"request-through-reopened-first-query"}
    preset={"status":"reopened","independent_audit":True,"first_query_ok":True,
            "wall_ms":30,"phases_ms":dict.fromkeys(gate.PHASES,3),
            "peak_private_bytes":70,"artifact_bytes":5,"artifact_sha256":C,
            "canonical_policy_sha256":D,"ev_cbb":[1,-1],"br_cbb":[2,-.5],"half_nashconv_cbb":.75}
    preset.update({k:lock[k] for k in ("request_sha256", "tree_sha256", "weights_sha256", "output_contract", "clock_boundary")})
    a=dict(preset,binary_sha256=A,wall_ms=40)
    b=dict(preset,binary_sha256=B)
    r={"schema":1,"study":{"one_changed_factor":"reuse scratch storage","mechanism":"avoid per-node allocation","predicted_tradeoff":"retain peak scratch by depth","scope_and_exclusions":"synthetic test, no real measurement"},"mode":"matched-windows-acceptance","contract":copy.deepcopy(lock),
       "runners":{"control":{"revision":REF,"binary_sha256":A},"candidate":{"revision":HEAD,"binary_sha256":B}},
       "host_preflight":{"physical_windows":True,"job_object_cap_verified":True,"under_budget_reopens":True,
                         "over_budget_no_output":True,"retry_reopens":True,
                         "cancel_no_output":True,"timeout_no_output":True,"retry_after_cancel_reopens":True,
                         "write_failure_no_output":True,"truncated_artifact_rejected":True},
       "pairs":[{"id":str(i),"start":"fresh-process","order":["control","candidate"][::(-1)**i],
                 "control":copy.deepcopy(a),"candidate":copy.deepcopy(b)} for i in range(3)]}
    return r, lock

class GuardTests(unittest.TestCase):
    def test_positive_synthetic_control(self):
        r,c=sample()
        with contextlib.redirect_stdout(io.StringIO()) as out:
            gate.validate(r,c,HEAD,REF)
        self.assertIn("NOT_GRANTED",out.getvalue())
    def test_small_case_cannot_be_promoted(self):
        r,c=sample(); c["range_counts"]=[3,3]; r["contract"]=c
        with self.assertRaisesRegex(ValueError,"toy test"):
            gate.validate(r,c,HEAD,REF)
    def test_reject_mutations(self):
        mutations={
            "no research scope":lambda r:r["study"].update(scope_and_exclusions=""),
            "tree":lambda r:r["contract"].update(tree_sha256=A),
            "range":lambda r:r["contract"].update(weights_sha256=B),
            "rule":lambda r:r["contract"].update(rule_id="cfr+"),
            "precision":lambda r:r["contract"].update(precision="f32"),
            "audit cadence":lambda r:r["contract"].update(audit_every=200),
            "cancel emits output":lambda r:r["host_preflight"].update(cancel_no_output=False),
            "corrupted file opens":lambda r:r["host_preflight"].update(truncated_artifact_rejected=False),
            "weak guard":lambda r:r["host_preflight"].update(job_object_cap_verified=False),
            "missing retry":lambda r:r["host_preflight"].update(retry_reopens=False),
            "same repeated trial":lambda r:r["pairs"][1].update(id="0"),
            "warm trial":lambda r:r["pairs"][1].update(start="warm"),
            "always same order":lambda r:r["pairs"][1].update(order=["control","candidate"]),
            "tree drift inside one run":lambda r:r["pairs"][1]["candidate"].update(tree_sha256=A),
            "output cut moved":lambda r:r["pairs"][2]["control"].update(clock_boundary="train-only"),
            "wrong binary":lambda r:r["pairs"][0]["candidate"].update(binary_sha256=A),
            "wrong revision":lambda r:r["runners"]["candidate"].update(revision=REF),
            "timeout":lambda r:r["pairs"][0]["candidate"].update(status="timeout"),
            "no reopen":lambda r:r["pairs"][0]["candidate"].update(first_query_ok=False),
            "no oracle":lambda r:r["pairs"][0]["candidate"].update(independent_audit=False),
            "missing phase":lambda r:r["pairs"][0]["candidate"]["phases_ms"].pop("train"),
            "over budget":lambda r:r["pairs"][0]["candidate"].update(peak_private_bytes=101),
            "broken EV":lambda r:r["pairs"][0]["candidate"].update(ev_cbb=[1,1]),
            "cancelled regrets":lambda r:r["pairs"][0]["candidate"].update(br_cbb=[2.25,-.75]),
            "quality miss":lambda r:r["pairs"][0]["candidate"].update(half_nashconv_cbb=2.1),
            "policy change":lambda r:r["pairs"][0]["candidate"].update(canonical_policy_sha256=C),
            "peak regression":lambda r:[p["candidate"].update(peak_private_bytes=80) for p in r["pairs"]],
            "slower":lambda r:[p["candidate"].update(wall_ms=41) for p in r["pairs"]],
            "false speedup":lambda r:r.update(claimed_wall_speedup=10),
        }
        for name, mutate in mutations.items():
            with self.subTest(name=name):
                r,c=sample(); mutate(r)
                with self.assertRaises(ValueError):
                    gate.validate(r,c,HEAD,REF)

if __name__ == "__main__":
    unittest.main()

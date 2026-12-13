import { describe,expect,it } from "vitest";
import { rollingParts,rollDirection } from "../../../../shared/live-ui/interface/rolling-value";

describe("exact rolling counters",()=>{
  it("compares large balances, decreases, and changed hashrate units without Number precision loss",()=>{
    expect(rollDirection("9,007,199,254,740,992 QASPA","9,007,199,254,740,993 QASPA")).toBe("up");
    expect(rollDirection("1,234,567.89012345 QASPA","1,234,567.89012344 QASPA")).toBe("down");
    expect(rollDirection("999.99 GH/s","1.00 TH/s")).toBe("up");
    expect(rollDirection("1.00 TH/s","999.99 GH/s")).toBe("down");
  });
  it("anchors positions across grouping and fractional length changes",()=>{
    const get=(value:string,key:string)=>rollingParts(value).find(p=>p.key===key)?.char;
    expect(get("999","i0")).toBe("9");
    expect(get("1,000","i0")).toBe("0");
    expect(get("12.3 QASPA","i0")).toBe("2");
    expect(get("12.34 QASPA","i0")).toBe("2");
    expect(get("12.34 QASPA","f0")).toBe("3");
    expect(rollingParts("—").map(p=>p.char).join("")).toBe("—");
  });
});

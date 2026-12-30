// @environment
// Keys, signatures and messages that rt made with `crypto.subtle`, which Node 24 reads: the `.out` is the one of Node
// (021 SC-003). `web-crypto-interop.ts` has those that Node made. A signature of another message is refused.
interface Made {
  name: string;
  hash: string;
  curve: string;
  jwk: JsonWebKey;
  out: string;
}

const MADE: readonly Made[] = [
  {
    name: "ECDSA",
    hash: "SHA-256",
    curve: "P-256",
    jwk: {"crv": "P-256", "d": "d9cviwcbbhG_E0wRAFDh8RRpAaSALAEV81CcI2yYToo", "kty": "EC", "x": "vjZ5YnQSL6Ucbn7nL5UmOt2lHEWWTmnIweDp8kCvUws", "y": "zCtNXTUzGvAIDO-z9Oo08EbTQNX6W87HXPIZEDugvMc"},
    out: "475ccdf2d00e320aa78c23540bdd692a43b314ae21a493e08b3e5e42b753cc3ce489cba3ae77e7053d4724cf1ce9e7c59a454aef4885f9a9aa1b887be0a39a19",
  },
  {
    name: "ECDSA",
    hash: "SHA-384",
    curve: "P-384",
    jwk: {"crv": "P-384", "d": "c3co_rtgSgnhQCpLH83vpaR7ET4IlzKkPKfInAFNtVXnxqhla6kJVqnaUxVJu1LZ", "kty": "EC", "x": "4YeDCIfSxJPVcAAQScxyqfUQUHEATHLloexJwiUlqygmu-ca8UkpF8qzmAXQaRqq", "y": "MSvu-6RlKxTNH08FxbOMnXF1dqShz8HPj4QGcyRpCtDEyqU3W1DA4JXnzhhuxE23"},
    out: "150fcf1a8d8df5d5d92ec11d7acc8ba89a14f2a54e2d779c5e837e88f50a8bd1842a5b37d5d92beba05610b6597e409877c02d6a5f2686fafa5aaedecafd3f65139b8c1b7dc9592681a3a07cadeba6d9ab781113825a017835f478f91935dc2d",
  },
  {
    name: "RSA-PSS",
    hash: "SHA-256",
    curve: "",
    jwk: {"alg": "PS256", "d": "qpfhdVf8fzfwiV8I5-viDm43JQxyYym5l-ST234caVSR6nuVIoCRfWOW85DKUi3-6NK-IuONxfWLPivyeG_GYw1-M2nobsLXfZz474YRKYU6oLG9hmxDU3p-CS-CojbQI_2CfWyJG_Xuh_udIV-O04GgAarDEGRAT4QgIvl8B3aTNoD6MklCaugRi_GD6lx227v0buY9Sy-CjaLuRb6hQDaz0_xs7ZTcZfoQJvXQX8xhdda69IgVAZFvE0Sf8TtGln_VaMIOPF1ReffCA5MC4488xcgtosi_qBp1vCDpeC2xwJJS0Y8EbBorVdYjilOZkl_rV1XfvHS3tZboin0IAQ", "dp": "h6EC0qHMXER1d4knE1Vh7BzKtU0tKNm-1VCamkX1G5gw5plaSraJ_aP3SgDxiIi-M8YhIUnWHv-gxJtA_m65JaWM-znAuYuy-H7dNpsQKwQ15kVlVs30vWQookkiNRY6vIJPkuGodZUTMKJD_FnGALvN5Oe9C4nQqhNQDxzmgXE", "dq": "sQUquYv_hsP-6tWToPozSRbvh6BpnDRUBvJlOrZX_Y8yREvQwbtURBR9tUvb2YjlClW4ddfED_G9clAO_mWHPqyqsP_2QrX_Q8kdCq59jDTtRnonPfkkCoonWzTke0gs85VuIfjhULTA75PrjS8wf6GuyblO4AiMUZCo41a1aGk", "e": "AQAB", "kty": "RSA", "n": "0TW13oz2TOXcv7D896sfjRuemQEIMwcwcs7ZXtJHn6joFOmeCU0zzardxfBanFKNwJ7_pMxrgRbFE5RQgALA7u0momBm0yOYEboNjLf0k-HSMZKxeepHbvlWyBzgMysp0v9Duz5Et1WWhi4qcqXJrBLy1SEiUIObEweWG7cuTJbwOSmDdpNWpBedLjmFJ1DxrcK6R06TdtEUJDnxV2uStp9hTx-FravST_PJhIfEAtpIL5xoI5cbTd0SxO5J-o8SIwa7jZ42p7F4xveRjDFCKEllv19-B_fgLIuCQaCML9CxCVKwukbSqukC7_izJgq37ebTxQRk9YCMn7IYKypqzQ", "p": "8KAv0MvLigbUz6xijNoIDKG2xs_BZKVhCxywthKt7hLhlQOVBswcovuumSFfV2s-CtdP-FBw8ItETiUEpBqqEZDbxkbhnQM4G59Zmm78Ii6h59m3EYO5qxH6HMlIa_J4moy8-tMkuX1GXeZc2sFzaxjpTT2xITqog0_9IkTz0bU", "q": "3pOqq_uz7NzT1derW88fWKrr_RKOgQ2e4JLafyLNF51-sswTiRqTbeXKmgBoitc-HIeM5JSXQHtI0o1FEnR1cZ3Jj0uHmpHexx9Lgz8jT9kRuPe5CjP2m5OLbaPFZbbytpwkyzEqRVmjJUR3ZKd4KbL9iVRtD4W01eifqWYvw7k", "qi": "VRzfNPmRnULmqNKJMktC6k1rPWOmdH6zik7f_qIA5PVKDI49t4a4wyWk_mH7h2ka7g6jsncGvjOA8Zdtro5T9eQUtlXpVydqx69YR8jOuaV0b6gkRyZ1KoGmdn0t9BTFIxxL6vZVqUeYvHuSp79Xh9vpY_6MSRNvm-WSsvHrmYY"},
    out: "a06af4137e8aad4164ef48cb9be32a2c0a3a707f750fce08d530babbbdf4df79c0641210fbc79d802b00c15fbb510b0ea6a83befdb5d785d3a5792bfed5830edd7f2664a9d15f091a5098c0266aebb55e79ff06f3d686674dd3cf935efebb16aee6f2a6a28a26732090f4316ba1250dd5b4a3a3757e598368893fee322de6ebd43a15bf5465c8dada4b31433603cac0a45c43bb9096a91a61c70717d46e8ad1ab2f26be05aa9ab93e8adc61bae1c0cf296f1c5e50d1115f535fc1b68af140e50fa8b4156e6390a318341b3a8387d7430b4c92ab83acc8aad9f48b42f4b4a196d1df031ea8a4dcf2f424ac0eda4e5bf60889b238d1fa376ad2f9a083a8e261d6e",
  },
  {
    name: "RSA-OAEP",
    hash: "SHA-1",
    curve: "",
    jwk: {"alg": "RSA-OAEP", "d": "ztuzpRELCvBEvPsO-sg4WGSxmE0fkvuhPtoiUN-NJaPlBbuay3muJzT9UlmQax6x6OYIEwMCciAgbP-GRTerRro2CFmqZ6zhxWnX865lnkSbz2gX7emMW3pX5kiAJegRJA2C_TKrCuwwP0VdhJAaDaxcY_0l162NQgXS1f7a6FRCigDsh444J2Uaz7v6aS_OoDIbYG5OPUJAg5wHxaapw9q3g_SYfjea_V6BexKuQyajbxTNyVHlQ9v36NCftEfzS_jroKHo3DJLAwflkWb866LPYWpzlEM6r7rQ-gpCPTWEcCvJhYk1UmRKP89a9IfGOJBwTIlIC36oCrj-rrMjUQ", "dp": "14mmj5lqQBQmSqE7fS2mkkDeuzq4-IYAeb-SB7SZTZxPz2LTqYspXdqrO9-5iPIlOI7GVlkGvmv7AowLpqVmeA1bVf8dl8jPbbraMfFEZR5uwc4grCjf-XjxxwRLsWXpj9VXRvoyTaBXUmVZB33Qh-HJGs1Cd4zLGSh0Dfb44Bk", "dq": "TRLEkm-5YkaEhLRFQii0kbJUsBL5XqtuaWkQAdP5TZ0xLcGJAjyo0LCji5TA83WdlHRfOGgf3FWApBky5ZPDElTV1PfRGx8E6MnQnluhsct1h4NA3_jR08kIXiFcLIquRXg5FmJbJd92dCao7NCdel2MHAoKDQGUBuUEGeJMvbE", "e": "AQAB", "kty": "RSA", "n": "1iNX9v5Wp9EwddCydlKC6XHTLQ-3mk6NlBrGFCMK3K7PX51mzFgcHXd66ZTcwRKysAlSDdmRHo9sN4b-nbPT2ln5d7xN2pwErwpUOCr3D-mnsdPdZPbJHIn3lWkoN0DgbG3nHC_cmaPG5r7rpeGorBd6TUfRmSrUhmAKVbls9hGJzPVnh_wbKzVr4CxBGstTB8jTvqrYPXi1pqwx-pfbWP9oDSd6Yh61J3X07GFbzmb3SlpkO74r0079y_Iq-2hV3CAGjrNo6rhSJmCTbzE8F5hvOWV_x6E5PPhZ2N251D9JELP5w0dg8C9k1LRpGJaFJqqdDvYJ_dEW-yuMjgzbFw", "p": "6zlwkJmTws-d6Y7Edw-nDpO1KOEryTmWpwGi000YjA3Vy5f_GQtRW-AvkYzsPV5OYcrlTTDxjgCwLIBb4xWgZXDhgiriPWFHFUX_aBUaaBALmKb7jyg-Nx2ZUDiOPK1uKaLTHuvd_253Vz2FULOf63q6BYSRGRSGU3eSsM6Pxw8", "q": "6Q0hTHhtQVzw_YdnwZygqcmZ7kdnsyQVshX8ZW-bevBS50yL_GG9ZlPQ_kdxCZj4QKerrQdxv8McrF-c9XjWkRcIvPRUyxAWZGG4bM84NyYwppjYC3QUdudQ5erQYBV7ko_AS-rB8hfo_KKVqu3QXUxm0zaFvamx0G-hHjHT63k", "qi": "b0Id_xuxlTONlW8-QBTXgoPScBt0qQKqM55s1fFWtebZTTIYy_NNs6mFSctsHWyCmLjN0dVCOdSo64Dl0sxNF_m7t30lVeJBrjpPsnGC9n6VwtwwPCeIrL7OcDpKLqnSP9O9WmCQ5kbQnY_n3OZe4EMjlOFiqJi7KxYf1C07ghk"},
    out: "b4d459c77a2b47d4193f10acd81da8094876b4b9c66a3a121f8c282629e2438c67deae052cc0c58bc20191f5971d6de17de59352b22104e23c642ac25310bb804c752de1633d8bc96ea6e52dba077ef10d3b38f3dcead3fc6fae43c22d56174be03b73508adef4a97c6f77530727004d182777f5fcaa83ced5cf1dd6a5e3ddb3dc29e8f869f8af5d2375a4f7a7d81f5d558976dc864105ee556ecff3f1e4202c7f45fefd5ddfc3d707ee37b052fae635292d1d163d446a93efb0359d714a9a0355163f7370cbf998981191660afc0670c1bb20680a06254114746caf45cfdcd343fdc6b06a38d9c9204b8693705482d7fb1e6b50f92252861c188bdfd32fa615",
  },
  {
    name: "RSA-OAEP",
    hash: "SHA-256",
    curve: "",
    jwk: {"alg": "RSA-OAEP-256", "d": "S1flCWjPI-2mpX8G2HpsWS6Zzr8CdvcQQF5wkMqvlkaPkGBGwxmJRWjEcrZY4ozHwDn6R63CCpbl1uOD7TBBWfVv7rmF2PYJFzZqDDteQzAJkMvkcEe52_yj1isllY2Kr6IRqVgi3mEYpVJzq1BfKJ1Rvw3tQ_04xArNiyCEnM2rr4E9GWrRS_GcqesTofqlgEiz_tJuolnFSJ3mUZm-TQQF9KHyN3WpF9Q0rikL3cPi1DWEmmJRTrTbgiv-2xPeKUQBHs4PnqMKQ5c0klJK_q1IpQl5DSZ0MMFxDfMCs-jhOwlRFRSmz5KnrTPc5cLd-3RQJZhbmWzaxDlkbXXoUQ", "dp": "OqQKUA2ARAJv4YUCPIyhIaLLxZ79Ej1eEzo9_jC-pS_aF2uLzicBPYtO0EfoutudWLmHmm8oUZHjhQBdnfcXz4dz0PCrIbSx9MftlGyMTR9aVne4M28ZcsR0b5knkmYiFOgjaSdJ1ZQXXXqcFYq5lpW5C8fpNyEPVNw5Na7LkL0", "dq": "RSy-Mejk2GPd7UhXph2MlyyQEKMgmhWko-ClHviHqu-UljVsrqW7jtk3b-ukieQWMyoGeajMg1Mk6cbXdCgqFSh3bgJ4s2CtfbmkPutOslQSUd4ase5PsRhkUMDe5eZVktRvZL--CHbll2921rX4bQ7Qf4dl-y93hk6COcEolBU", "e": "AQAB", "kty": "RSA", "n": "p0qgx2We5orLZd-QoYq1wOJdBhQQJj633kRaeQmc_o-_zwMUiGpoI66gT-M8aItqp7ifmjX_TySa2b7NLkg34ACkEJiM4BTVaGMYInZk8bn2FcPjPa-H2wES7pwmuTf2Qu3vp4xesvsrUWHO7LYFa7D9XdeEF9ItUfD0-_5VHRBvXBOkOTquCfCssJmPrt_x2amAjq8i6OK7oIys4PPOKt6MNaPZ6o3i52mRZ8tGb7to3TOJAYi0I4A_0Vz3Yt9uJbb7roQuhe6Y3jEn5EGoPkcB9PQ1sCsax8SEwA2CgZFINcAVmLEvqFgTkKCetb-KcXKZWQcieWRK3hLzN5UwPQ", "p": "0MC-SLH-oWWXipgtobR9IBCmibPkGEj6-XgFdPuzb3kpkTlOwai4gXCcke8pHYMhrw3wF3SJ1179V6-35AgzfJxYHFF8tairOZEtpIgPtWf6S9dgoaCtHxdgwU7xnZKnaKDAeErMJQPvOViLR4qDrOQn9RyFJUVBd0ZrGUe96ic", "q": "zSeW4zCScjvlmZ31F6uCSmMz-65dbvwdrLKCcJ97siRHJrF3NT-UXHSRs_5KcDGtLvebw9fxIGkBy3LdlOfz67uoH6AQMZlGw64As5rcUJG-aAk6XUrJbc0i1kkSl0PPorJKwjJnG1Pf0kaN6lKczM9K40qxXpJS3-8Ly9yIBPs", "qi": "jIDfNx30xBJVCVKIuMiwQSMGtAvaGtUI93AbhnFpL6KG_JITmTZfL_fu5AszYRv_SphAGx-WKW_xoRJbUJlUg9h84EwFXtl6KjqG2tz6Wq26UueEukuiWse-gJa6aCiWj_8y1p15Oanpwa17KmWjk2Vq6r3ExlgNWWZ9p1FE8Gs"},
    out: "5f08a9ea66105f48926090fe0f4263666c1bf8e44f4029475f94d429855f70f8f2c3e51eceaa19db7cc89b867437a623eb170b6f013ca00c4e6472911a1a8bddc36736e0f65849ef5b52961e6e556300fce47ad752fb4a70beb7e9122f76aaa83c98690d80bcab7106899a0adde9f7f475233cc4db8b307f8078a5b574576917f634f5c62c7e75d1e86fd10627a1fe1e24191af448685bebcd7df315226192667bce61045c06d3646b931dde6760ad419eca898266a010fc44f7d9b90e669e138c6d04e6be11c4bb775bdb7b4f6235f32aac8471ef9eac34c4b17d1641c760f03b76e43dcb134e1fceb697909e798ace5f7d38cb2eba63242526121b88767b96",
  },
  {
    name: "Ed25519",
    hash: "",
    curve: "",
    jwk: {"alg": "Ed25519", "crv": "Ed25519", "d": "dkVlHgcigFZzURjBKrfJLw2rzEK_85PrxpcPmhl2Oko", "kty": "OKP", "x": "2ehoST40GuHNcC9dEgNnroxo1cCOnecRF2qDfkT4b3w"},
    out: "7bfa1a0f896eb5c8022a8caa274d84daf3fa293e9c3681b2943c2dcdebb809c32918e17b4661d4307dd6483807ffe9da8ae1d517575502794f89f0f0aa49470d",
  },
];

const DATA = new TextEncoder().encode("what rt signs and Node reads");
const OTHER = new TextEncoder().encode("what rt signs and Node read.");

function read(hex: string): Uint8Array<ArrayBuffer> {
  const bytes = new Uint8Array(hex.length / 2);
  for (let at = 0; at < bytes.length; at++) {
    bytes[at] = Number.parseInt(hex.slice(at * 2, at * 2 + 2), 16);
  }
  return bytes;
}

async function opened(row: Made): Promise<string> {
  const algorithm = { name: row.name, hash: row.hash };
  const key = await crypto.subtle.importKey("jwk", row.jwk, algorithm, true, ["decrypt"]);
  return new TextDecoder().decode(await crypto.subtle.decrypt({ name: row.name }, key, read(row.out)));
}

async function verified(row: Made): Promise<string> {
  const algorithm = { name: row.name, hash: row.hash, namedCurve: row.curve };
  const { alg = "", crv = "", e = "", kty = "", n = "", x = "", y = "" } = row.jwk;
  const parts: JsonWebKey = kty === "RSA" ? { kty, alg, n, e } : kty === "EC" ? { kty, crv, x, y } : { kty, crv, x };
  const key = await crypto.subtle.importKey("jwk", parts, algorithm, true, ["verify"]);
  const params = { name: row.name, hash: row.hash, saltLength: 32 };
  const own = await crypto.subtle.verify(params, key, read(row.out), DATA);
  const other = await crypto.subtle.verify(params, key, read(row.out), OTHER);
  const hidden = await crypto.subtle.importKey("jwk", row.jwk, algorithm, true, ["sign"]);
  return `${own} ${other} ${hidden.type}`;
}

export async function run(): Promise<string> {
  const lines: string[] = [];
  for (const row of MADE) {
    const said = row.name === "RSA-OAEP" ? await opened(row) : await verified(row);
    lines.push(`${row.name} ${row.curve}${row.hash} ${said}`);
  }
  return lines.join("\n");
}

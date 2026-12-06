# Tencent Translate Policy and Alternatives Assessment

**English** | [简体中文](zh-CN/translation-alternatives.md)

As of 2026-11-17, Tencent Machine Translation is no longer suitable as the default choice for new users. Mark Shot currently defaults to Bilibili Index-Translate, while also supporting Baidu, Youdao, and OpenAI-compatible/model-based interfaces. The Tencent option remains available for users who already hold existing accounts.

## Official policy check

- The [Tencent Cloud quickstart](https://cloud.tencent.com/document/product/551/104415) notes that TextTranslate and TextTranslateBatch are being sunset, no longer accept new users, and recommends migrating to TokenHub.
- The [Tencent Cloud International announcement](https://intl.cloud.tencent.com/announce/detail/101482) schedules affected APIs for monthly QPS reductions starting October 2026 and zero QPS from 2027-10-01. Account console notices govern the exact regions, accounts, and endpoints affected; the 2030-12-31 date mentioned in Issue #154 does not apply uniformly to all text translation endpoints.
- A [separate Tencent deprecation notice](https://cloud.tencent.com/announce/detail/2274) covers document, image, speech translation, and language detection and should not be conflated with text translation notices. Free-tier quota changes and API availability are separate policies that existing account holders should verify independently.

## Alternatives comparison

| Service | Official free quota | Overage price | Status in this release |
| --- | --- | --- | --- |
| [Alibaba Cloud General Machine Translation](https://help.aliyun.com/zh/machine-translation/product-overview/pricing-of-machine-translation-general-purpose-edition) | 1M characters/month shared across primary and sub-accounts | 50 CNY / 1M chars | No native signing client; usable via custom command |
| [Volcengine Text Translation](https://docs.volcengine.com/docs/machine-translation/product-billing?lang=zh) | First 2M characters/month | 49 CNY / 1M chars | No native signing client; usable via custom command |
| Bilibili Index-Translate | Free quota terms not verified here | Pricing terms not verified here | Built-in default; no API key required |
| OpenAI-compatible, Responses, Gemini, Anthropic | Depends on provider and model | Depends on provider and model | Supported with custom URL, key, model query, and manual model input |
| Baidu, Youdao | Depends on account plan | Depends on account plan | Supported via native APIs |

Alibaba Cloud and Volcengine pricing rows above come from the cited official billing pages read during that review; character accounting rules and account terms are governed by those pages. LLM token billing cannot be directly compared with character-based machine translation billing.

## Assessment conclusion

When a fixed monthly free character quota is needed, evaluate Volcengine first (higher official free quota and slightly lower overage rate than Alibaba Cloud); Alibaba Cloud is also suitable if you already manage Alibaba Cloud accounts and permissions. Adding either as a native provider requires implementing provider authentication, language code mapping, and error handling rather than routing them through LLM endpoints.

Users can configure any currently supported service in **Settings → Translation**. When using model-based providers, confirm the endpoint type, base URL, and model name supported by the provider; existing Tencent credentials are not automatically migrated.

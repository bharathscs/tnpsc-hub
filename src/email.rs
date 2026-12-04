use crate::config::Config;
use lettre::{
    message::{header::ContentType, Mailbox, MultiPart, SinglePart},
    transport::smtp::authentication::Credentials,
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
};
use serde_json::json;
use std::future::Future;
use std::pin::Pin;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

pub trait EmailSender: Send + Sync {
    fn send_otp<'a>(
        &'a self,
        to_email: &'a str,
        to_name: &'a str,
        otp: &'a str,
    ) -> BoxFuture<'a, Result<(), EmailError>>;
}

#[derive(Debug)]
pub enum EmailError {
    NotConfigured(String),
    DeliveryFailed(String),
}

pub struct ProductionEmailSender {
    config: Config,
    http: reqwest::Client,
}

impl ProductionEmailSender {
    pub fn new(config: Config) -> Self {
        Self {
            config,
            http: reqwest::Client::new(),
        }
    }

    async fn send_via_resend(
        &self,
        api_key: &str,
        to_email: &str,
        to_name: &str,
        otp: &str,
    ) -> Result<(), EmailError> {
        let from = self
            .config
            .smtp_from
            .clone()
            .unwrap_or_else(|| "TNPSCHUB <onboarding@resend.dev>".to_string());
        let (text_body, html_body) = build_otp_bodies(to_name, otp);

        let res = self
            .http
            .post("https://api.resend.com/emails")
            .bearer_auth(api_key)
            .json(&json!({
                "from": from,
                "to": [to_email],
                "subject": "Your TNPSCHUB verification code",
                "text": text_body,
                "html": html_body
            }))
            .send()
            .await
            .map_err(|e| EmailError::DeliveryFailed(format!("Resend network error: {e}")))?;

        if !res.status().is_success() {
            let status = res.status();
            let body = res.text().await.unwrap_or_default();
            return Err(EmailError::DeliveryFailed(format!(
                "Resend API failed ({status}): {body}"
            )));
        }
        Ok(())
    }

    async fn send_via_smtp(
        &self,
        user: &str,
        pass: &str,
        to_email: &str,
        to_name: &str,
        otp: &str,
    ) -> Result<(), EmailError> {
        let from_str = self
            .config
            .smtp_from
            .as_deref()
            .unwrap_or(user);
        let from_mailbox: Mailbox = from_str
            .parse()
            .map_err(|e| EmailError::NotConfigured(format!("Invalid SMTP_FROM address: {e}")))?;
        let to_mailbox: Mailbox = to_email
            .parse()
            .map_err(|e| EmailError::DeliveryFailed(format!("Invalid recipient email: {e}")))?;

        let (text_body, html_body) = build_otp_bodies(to_name, otp);

        let email = Message::builder()
            .from(from_mailbox)
            .to(to_mailbox)
            .subject("Your TNPSCHUB verification code")
            .multipart(
                MultiPart::alternative()
                    .singlepart(
                        SinglePart::builder()
                            .header(ContentType::TEXT_PLAIN)
                            .body(text_body),
                    )
                    .singlepart(
                        SinglePart::builder()
                            .header(ContentType::TEXT_HTML)
                            .body(html_body),
                    ),
            )
            .map_err(|e| EmailError::DeliveryFailed(format!("Failed to build email: {e}")))?;

        let creds = Credentials::new(user.to_string(), pass.to_string());
        let mailer = if self.config.smtp_port == 465 {
            AsyncSmtpTransport::<Tokio1Executor>::relay(&self.config.smtp_host)
                .map_err(|e| EmailError::DeliveryFailed(format!("SMTP relay error: {e}")))?
                .port(self.config.smtp_port)
                .credentials(creds)
                .build()
        } else {
            AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&self.config.smtp_host)
                .map_err(|e| EmailError::DeliveryFailed(format!("SMTP STARTTLS error: {e}")))?
                .port(self.config.smtp_port)
                .credentials(creds)
                .build()
        };

        mailer
            .send(email)
            .await
            .map_err(|e| EmailError::DeliveryFailed(format!("SMTP send failed: {e}")))?;

        Ok(())
    }
}

impl EmailSender for ProductionEmailSender {
    fn send_otp<'a>(
        &'a self,
        to_email: &'a str,
        to_name: &'a str,
        otp: &'a str,
    ) -> BoxFuture<'a, Result<(), EmailError>> {
        Box::pin(async move {
            if let Some(api_key) = self.config.resend_api_key.as_deref() {
                return self.send_via_resend(api_key, to_email, to_name, otp).await;
            }
            if let (Some(user), Some(pass)) = (
                self.config.smtp_user.as_deref(),
                self.config.smtp_pass.as_deref(),
            ) {
                return self.send_via_smtp(user, pass, to_email, to_name, otp).await;
            }
            Err(EmailError::NotConfigured(
                "Email transport not configured (missing SMTP or Resend credentials)".to_string(),
            ))
        })
    }
}

fn html_escape(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn build_otp_bodies(to_name: &str, otp: &str) -> (String, String) {
    let text = format!(
        "Vanakkam {to_name},\n\nYour TNPSCHUB verification code is: {otp}\n\nThis code expires in 10 minutes. If you did not request this, you can safely ignore this email.\n\n— TNPSCHUB"
    );
    let safe_name = html_escape(to_name);
    let safe_otp = html_escape(otp);
    let html = format!(
        r#"<div style="font-family:Inter,Arial,sans-serif;background:#faf8f3;padding:24px;color:#18263b">
  <div style="max-width:480px;margin:0 auto;background:#ffffff;border:1px solid #ece9e2;border-radius:14px;padding:28px">
    <div style="font-weight:800;font-size:18px;color:#10233f;margin-bottom:14px">TNPSC<span style="color:#d58c19">HUB</span></div>
    <p style="margin:0 0 12px">Vanakkam {safe_name},</p>
    <p style="margin:0 0 18px;color:#596477">Use this verification code to complete your TNPSCHUB registration:</p>
    <div style="font-size:32px;font-weight:800;letter-spacing:8px;text-align:center;background:#faf8f3;border:1px solid #e8e9eb;border-radius:10px;padding:14px;color:#10233f;margin-bottom:18px">{safe_otp}</div>
    <p style="margin:0;font-size:12px;color:#778296">This code expires in 10 minutes. Never share this OTP with anyone.</p>
  </div>
</div>"#
    );
    (text, html)
}

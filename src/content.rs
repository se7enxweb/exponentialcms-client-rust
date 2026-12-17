use serde::de::DeserializeOwned;

use crate::models::{Content, ContentBase};

impl ContentBase {
    /// Reads the field `identifier` as a value type of the contract ([`crate::models::Image`],
    /// [`crate::models::RichText`], `Vec<crate::models::ContentReference>` ...) or as any other type serde can
    /// read it into.
    ///
    /// `Ok(None)` when the content has no such field or its value is `null`; an error when the value is not of
    /// that type.
    ///
    /// ```
    /// # use exponentialcms_client::models::{Content, Link};
    /// let content: Content = serde_json::from_value(serde_json::json!({
    ///     "id": 57, "remoteId": "r57", "classIdentifier": "link", "className": "Link", "name": "Home",
    ///     "language": "eng-GB", "languages": ["eng-GB"], "mainLanguage": "eng-GB", "published": null,
    ///     "modified": null, "ownerId": 14, "sectionId": 1, "mainLocationId": 59, "url": null, "location": null,
    ///     "href": "https://www.example.com/api/content/v1/content/57",
    ///     "fields": {"title": "Home", "location": {"url": "https://www.example.com/", "text": "Home"}}
    /// })).unwrap();
    ///
    /// let link: Link = content.field("location").unwrap().unwrap();
    /// assert_eq!(link.text.as_deref(), Some("Home"));
    /// assert_eq!(content.field::<String>("title").unwrap().as_deref(), Some("Home"));
    /// assert!(content.field::<String>("missing").unwrap().is_none());
    /// ```
    pub fn field<T: DeserializeOwned>(
        &self,
        identifier: &str,
    ) -> Result<Option<T>, serde_json::Error> {
        match self.fields.get(identifier) {
            None | Some(serde_json::Value::Null) => Ok(None),
            Some(value) => T::deserialize(value).map(Some),
        }
    }
}

impl Content {
    /// Reads the field `identifier` as a value type of the contract or as any other type serde can read it into,
    /// like [`ContentBase::field`]: `Ok(None)` when the content has no such field or its value is `null`.
    pub fn field<T: DeserializeOwned>(
        &self,
        identifier: &str,
    ) -> Result<Option<T>, serde_json::Error> {
        match self.fields.get(identifier) {
            None | Some(serde_json::Value::Null) => Ok(None),
            Some(value) => T::deserialize(value).map(Some),
        }
    }
}
